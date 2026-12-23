// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The functions themselves, named and declared as in the headers of SDL.
//!
//! Handles are the number of the device plus one: a stale one is harmless.
//!
//! # Safety
//! Pointers follow the documentation of SDL.
#![allow(non_snake_case, clippy::missing_safety_doc)]

use crate::devices::{hat, joystick_axis, Device, Devices, JOYSTICK_AXES, JOYSTICK_BUTTONS};
use crate::event::{self, RawEvent};
use directec_gamepad_hub::{Rumble, Update, MAX_MESSAGE, SOCKET};
use rustix::event::{eventfd, poll, EventfdFlags, PollFd, PollFlags, Timespec};
use rustix::io::Errno;
use rustix::net::{
    connect, recv, send, socket_with, AddressFamily, RecvFlags, SendFlags, SocketAddrUnix,
    SocketFlags, SocketType,
};
use std::ffi::{c_char, c_int, c_void, CStr};
use std::os::fd::OwnedFd;
use std::path::Path;
use std::ptr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

struct Connection {
    /// `None` once the application is gone.
    socket: Option<Arc<OwnedFd>>,
    wake: Arc<OwnedFd>,
    devices: Devices,
    start: Instant,
}

impl Connection {
    fn open() -> Result<Self, Errno> {
        let directory = std::env::var_os("XDG_RUNTIME_DIR").ok_or(Errno::NOENT)?;
        let address = SocketAddrUnix::new(Path::new(&directory).join(SOCKET))?;
        let kind = SocketType::SEQPACKET;
        let socket = socket_with(AddressFamily::UNIX, kind, SocketFlags::CLOEXEC, None)?;
        connect(&socket, &address)?;
        let wake = eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?;
        Ok(Self {
            socket: Some(Arc::new(socket)),
            wake: Arc::new(wake),
            devices: Devices::default(),
            start: Instant::now(),
        })
    }

    fn ticks(&self) -> u32 {
        // Wraps around after 49 days, as documented.
        self.start.elapsed().as_millis() as u32
    }

    /// Next event, after reading as few messages as possible.
    fn next(&mut self) -> Option<RawEvent> {
        loop {
            if let Some(event) = self.devices.events.pop_front() {
                return Some(event);
            }
            let time = self.ticks();
            let mut message = [0; MAX_MESSAGE];
            match recv(self.socket.as_ref()?, &mut message[..], RecvFlags::DONTWAIT) {
                Err(Errno::AGAIN) => return None,
                Err(Errno::INTR) => {}
                Ok((_, 0)) | Err(_) => {
                    self.socket = None;
                    self.devices.disconnect_all(time);
                }
                Ok((_, length)) => {
                    if let Some(update) = Update::decode(&message[..length]) {
                        self.devices.apply(update, time);
                    }
                }
            }
        }
    }
}

static CONNECTION: Mutex<Option<Connection>> = Mutex::new(None);
static USER_EVENTS: Mutex<u32> = Mutex::new(event::USER);

fn connection() -> MutexGuard<'static, Option<Connection>> {
    CONNECTION.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs `read` on an open device, or returns the default value.
fn with<T: Default>(handle: *mut c_void, read: impl FnOnce(&mut Device) -> T) -> T {
    let instance = handle as isize as i32 - 1;
    let mut connection = connection();
    let devices = connection.as_mut().map(|c| &mut c.devices);
    devices
        .and_then(|devices| devices.get(instance))
        .map(read)
        .unwrap_or_default()
}

fn open(index: c_int, count: impl FnOnce(&mut Device) -> &mut u32) -> *mut c_void {
    let mut connection = connection();
    let devices = connection.as_mut().map(|c| &mut c.devices);
    let Some(device) = devices.and_then(|devices| devices.connected(index)) else {
        return ptr::null_mut();
    };
    *count(device) += 1;
    (device.instance as isize + 1) as *mut c_void
}

fn close(handle: *mut c_void, count: impl FnOnce(&mut Device) -> &mut u32) {
    with(handle, |device| {
        let count = count(device);
        *count = count.saturating_sub(1);
    });
    if let Some(connection) = connection().as_mut() {
        connection.devices.clean();
    }
}

/// Lives until the device is closed, as documented.
fn name(handle: *mut c_void) -> *const c_char {
    let address = with(handle, |device| device.name.as_ptr() as usize);
    address as *const c_char
}

// SDL

#[no_mangle]
pub extern "C" fn SDL_Init(_flags: u32) -> c_int {
    let mut connection = connection();
    if connection.is_none() {
        *connection = Connection::open().ok();
    }
    if connection.is_some() {
        0
    } else {
        -1
    }
}

#[no_mangle]
pub extern "C" fn SDL_GetError() -> *const c_char {
    let message: &CStr = if connection().is_some() {
        c"no such controller, or not supported by DirectEC"
    } else {
        c"DirectEC does not share its controllers"
    };
    message.as_ptr()
}

#[no_mangle]
pub extern "C" fn SDL_GetTicks() -> u32 {
    connection().as_ref().map_or(0, Connection::ticks)
}

#[no_mangle]
pub extern "C" fn SDL_LogSetPriority(_category: c_int, _priority: c_int) {}

#[no_mangle]
pub unsafe extern "C" fn SDL_SetHintWithPriority(
    _name: *const c_char,
    _value: *const c_char,
    _priority: c_int,
) -> c_int {
    1
}

#[no_mangle]
pub extern "C" fn SDL_RegisterEvents(count: c_int) -> u32 {
    let mut next = USER_EVENTS.lock().unwrap_or_else(PoisonError::into_inner);
    let first = *next;
    match u32::try_from(count).ok().and_then(|n| first.checked_add(n)) {
        Some(end) if end > first && end <= event::LAST => {
            *next = end;
            first
        }
        _ => u32::MAX,
    }
}

#[no_mangle]
pub unsafe extern "C" fn SDL_PushEvent(event: *const RawEvent) -> c_int {
    let mut connection = connection();
    // SAFETY: a valid event according to the caller.
    let (Some(connection), Some(event)) = (connection.as_mut(), unsafe { event.as_ref() }) else {
        return -1;
    };
    connection.devices.events.push_back(*event);
    let _ = rustix::io::write(&connection.wake, &1u64.to_ne_bytes());
    1
}

#[no_mangle]
pub unsafe extern "C" fn SDL_WaitEventTimeout(event: *mut RawEvent, timeout: c_int) -> c_int {
    // Negative values wait without end.
    let limit = u64::try_from(timeout).map(Duration::from_millis).ok();
    let start = Instant::now();
    loop {
        let (socket, wake) = {
            let mut connection = connection();
            let Some(connection) = connection.as_mut() else {
                return 0;
            };
            if let Some(next) = connection.next() {
                if !event.is_null() {
                    // SAFETY: valid according to the caller.
                    unsafe { event.write(next) };
                }
                return 1;
            }
            (connection.socket.clone(), connection.wake.clone())
        };
        let left = limit.map(|limit| limit.saturating_sub(start.elapsed()));
        if left.is_some_and(|left| left.is_zero()) {
            return 0;
        }
        // Other threads use the connection meanwhile.
        let mut fds = vec![PollFd::new(&wake, PollFlags::IN)];
        if let Some(socket) = &socket {
            fds.push(PollFd::new(socket, PollFlags::IN));
        }
        let left = left.and_then(|left| Timespec::try_from(left).ok());
        let _ = poll(&mut fds, left.as_ref());
        let _ = rustix::io::read(&wake, &mut [0; 8]);
    }
}

// Joysticks

#[no_mangle]
pub extern "C" fn SDL_JoystickEventState(state: c_int) -> c_int {
    state
}

#[no_mangle]
pub extern "C" fn SDL_JoystickOpen(index: c_int) -> *mut c_void {
    open(index, |device| &mut device.joysticks)
}

#[no_mangle]
pub extern "C" fn SDL_JoystickClose(joystick: *mut c_void) {
    close(joystick, |device| &mut device.joysticks);
}

#[no_mangle]
pub extern "C" fn SDL_JoystickInstanceID(joystick: *mut c_void) -> i32 {
    with(joystick, |device| Some(device.instance)).unwrap_or(-1)
}

#[no_mangle]
pub extern "C" fn SDL_JoystickName(joystick: *mut c_void) -> *const c_char {
    name(joystick)
}

#[no_mangle]
pub extern "C" fn SDL_JoystickGetVendor(joystick: *mut c_void) -> u16 {
    with(joystick, |device| device.pad.vendor)
}

#[no_mangle]
pub extern "C" fn SDL_JoystickGetProduct(joystick: *mut c_void) -> u16 {
    with(joystick, |device| device.pad.product)
}

#[no_mangle]
pub extern "C" fn SDL_JoystickGetProductVersion(joystick: *mut c_void) -> u16 {
    with(joystick, |device| device.pad.version)
}

#[no_mangle]
pub extern "C" fn SDL_JoystickGetSerial(_joystick: *mut c_void) -> *const c_char {
    ptr::null()
}

/// `SDL_JOYSTICK_TYPE_GAMECONTROLLER`, or unknown.
#[no_mangle]
pub extern "C" fn SDL_JoystickGetType(joystick: *mut c_void) -> c_int {
    with(joystick, |_| 1)
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Guid([u8; 16]);

/// Same content as SDL: bus, vendor, product and version.
#[no_mangle]
pub extern "C" fn SDL_JoystickGetGUID(joystick: *mut c_void) -> Guid {
    const USB: u16 = 3;
    with(joystick, |device| {
        let mut guid = Guid::default();
        let pad = &device.pad;
        let ids = [USB, 0, pad.vendor, 0, pad.product, 0, pad.version, 0];
        for (bytes, id) in guid.0.chunks_exact_mut(2).zip(ids) {
            bytes.copy_from_slice(&id.to_le_bytes());
        }
        guid
    })
}

#[no_mangle]
pub unsafe extern "C" fn SDL_JoystickGetGUIDString(guid: Guid, text: *mut c_char, size: c_int) {
    let size = usize::try_from(size).unwrap_or(0);
    if text.is_null() || size == 0 {
        return;
    }
    let digits: String = guid.0.iter().map(|byte| format!("{byte:02x}")).collect();
    let length = digits.len().min(size - 1);
    // SAFETY: `text` has room for `size` bytes according to the caller.
    unsafe {
        ptr::copy_nonoverlapping(digits.as_ptr(), text.cast(), length);
        text.add(length).write(0);
    }
}

#[no_mangle]
pub extern "C" fn SDL_JoystickNumAxes(joystick: *mut c_void) -> c_int {
    with(joystick, |_| JOYSTICK_AXES.len() as c_int)
}

#[no_mangle]
pub extern "C" fn SDL_JoystickNumButtons(joystick: *mut c_void) -> c_int {
    with(joystick, |_| JOYSTICK_BUTTONS.len() as c_int)
}

#[no_mangle]
pub extern "C" fn SDL_JoystickNumHats(joystick: *mut c_void) -> c_int {
    with(joystick, |_| 1)
}

#[no_mangle]
pub extern "C" fn SDL_JoystickNumBalls(_joystick: *mut c_void) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn SDL_JoystickGetAxis(joystick: *mut c_void, axis: c_int) -> i16 {
    let axis = usize::try_from(axis).unwrap_or(usize::MAX);
    with(joystick, |device| joystick_axis(&device.pad, axis))
}

#[no_mangle]
pub extern "C" fn SDL_JoystickGetHat(joystick: *mut c_void, index: c_int) -> u8 {
    with(
        joystick,
        |device| {
            if index == 0 {
                hat(&device.pad)
            } else {
                0
            }
        },
    )
}

#[no_mangle]
pub extern "C" fn SDL_JoystickRumble(
    joystick: *mut c_void,
    low: u16,
    high: u16,
    milliseconds: u32,
) -> c_int {
    let Some(slot) = with(joystick, |device| {
        device.is_connected.then_some(device.slot)
    }) else {
        return -1;
    };
    let rumble = Rumble {
        slot,
        low,
        high,
        milliseconds,
    };
    let socket = connection().as_ref().and_then(|c| c.socket.clone());
    let flags = SendFlags::NOSIGNAL | SendFlags::DONTWAIT;
    match socket.map(|socket| send(&socket, &rumble.encode(), flags)) {
        Some(Ok(_)) => 0,
        _ => -1,
    }
}

#[no_mangle]
pub extern "C" fn SDL_JoystickRumbleTriggers(
    _joystick: *mut c_void,
    _left: u16,
    _right: u16,
    _milliseconds: u32,
) -> c_int {
    -1
}

// Controllers

#[no_mangle]
pub unsafe extern "C" fn SDL_GameControllerAddMapping(_mapping: *const c_char) -> c_int {
    // Android already knows the layout of every controller.
    0
}

#[no_mangle]
pub extern "C" fn SDL_GameControllerEventState(state: c_int) -> c_int {
    state
}

#[no_mangle]
pub extern "C" fn SDL_IsGameController(index: c_int) -> c_int {
    let mut connection = connection();
    let devices = connection.as_mut().map(|c| &mut c.devices);
    c_int::from(devices.is_some_and(|devices| devices.connected(index).is_some()))
}

#[no_mangle]
pub extern "C" fn SDL_GameControllerOpen(index: c_int) -> *mut c_void {
    open(index, |device| &mut device.controllers)
}

#[no_mangle]
pub extern "C" fn SDL_GameControllerClose(controller: *mut c_void) {
    close(controller, |device| &mut device.controllers);
}

#[no_mangle]
pub extern "C" fn SDL_GameControllerName(controller: *mut c_void) -> *const c_char {
    name(controller)
}

#[no_mangle]
pub extern "C" fn SDL_GameControllerGetAxis(controller: *mut c_void, axis: c_int) -> i16 {
    let axis = usize::try_from(axis).unwrap_or(usize::MAX);
    with(controller, |device| {
        device.pad.axes.get(axis).copied().unwrap_or(0)
    })
}

#[no_mangle]
pub extern "C" fn SDL_GameControllerGetButton(controller: *mut c_void, button: c_int) -> u8 {
    let button = u32::try_from(button).unwrap_or(u32::MAX);
    with(controller, |device| {
        device.pad.buttons.checked_shr(button).unwrap_or(0) as u8 & 1
    })
}

// Haptics: vibrations go through `SDL_JoystickRumble`. Wine refuses to load SDL
// if one of these is missing, and calls none for a joystick that is not haptic.

#[no_mangle]
pub extern "C" fn SDL_JoystickIsHaptic(_joystick: *mut c_void) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn SDL_HapticOpenFromJoystick(_joystick: *mut c_void) -> *mut c_void {
    ptr::null_mut()
}

#[no_mangle]
pub extern "C" fn SDL_HapticClose(_haptic: *mut c_void) {}

#[no_mangle]
pub extern "C" fn SDL_HapticDestroyEffect(_haptic: *mut c_void, _effect: c_int) {}

#[no_mangle]
pub extern "C" fn SDL_HapticQuery(_haptic: *mut c_void) -> u32 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn SDL_HapticNewEffect(_haptic: *mut c_void, _effect: *mut c_void) -> c_int {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn SDL_HapticUpdateEffect(
    _haptic: *mut c_void,
    _effect: c_int,
    _data: *mut c_void,
) -> c_int {
    -1
}

#[no_mangle]
pub extern "C" fn SDL_HapticRunEffect(
    _haptic: *mut c_void,
    _effect: c_int,
    _iterations: u32,
) -> c_int {
    -1
}

#[no_mangle]
pub extern "C" fn SDL_HapticRumblePlay(
    _haptic: *mut c_void,
    _strength: f32,
    _length: u32,
) -> c_int {
    -1
}

macro_rules! unsupported {
    ($($name:ident($($argument:ident),*);)*) => {$(
        #[no_mangle]
        pub extern "C" fn $name(_haptic: *mut c_void $(, $argument: c_int)*) -> c_int {
            -1
        }
    )*};
}

unsupported! {
    SDL_HapticGetEffectStatus(_effect);
    SDL_HapticNumAxes();
    SDL_HapticPause();
    SDL_HapticRumbleInit();
    SDL_HapticRumbleStop();
    SDL_HapticRumbleSupported();
    SDL_HapticSetAutocenter(_autocenter);
    SDL_HapticSetGain(_gain);
    SDL_HapticStopAll();
    SDL_HapticStopEffect(_effect);
    SDL_HapticUnpause();
}
