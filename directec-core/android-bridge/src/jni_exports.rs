// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::core::{Core, Failure};
use crate::session::{Panel, Session};
use directec_compositor::input::InputEvent;
use directec_compositor::server::{Finishing, FrameRate};
use directec_flux::{tell, Value as Told};
use directec_gamepad_hub::{axis, Pace, Pad};
use directec_presenter::Window;
use directec_steam_agent::saves::Keep;
use jni::objects::{JObject, JShortArray, JString};
use jni::sys::{jboolean, jfloat, jint, jlong, jstring};
use jni::JNIEnv;
use serde_json::{json, Value};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

static CORE: OnceLock<Core> = OnceLock::new();
static SESSION: Mutex<Option<Arc<Session>>> = Mutex::new(None);
static PACE: Mutex<Pace> = Mutex::new(Pace::new());

fn current() -> MutexGuard<'static, Option<Arc<Session>>> {
    SESSION.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with<T>(action: impl FnOnce(&Session) -> T) -> Option<T> {
    let session = current().clone();
    session.map(|session| action(&session))
}

fn core() -> Result<&'static Core, Failure> {
    CORE.get()
        .ok_or_else(|| Failure::new("internal", "NativeCore.init was not called"))
}

fn text(env: &mut JNIEnv<'_>, string: &JString<'_>) -> Result<String, Failure> {
    let string = env.get_string(string);
    string
        .map(String::from)
        .map_err(|error| Failure::new("internal", error))
}

fn give(env: &JNIEnv<'_>, text: &str) -> jstring {
    env.new_string(text)
        .map_or(std::ptr::null_mut(), |string| string.into_raw())
}

fn outcome(env: &JNIEnv<'_>, result: Result<(), Failure>) -> jstring {
    let answer = match result {
        Ok(()) => json!({ "ok": Value::Null }),
        Err(failure) => json!({ "error": failure }),
    };
    give(env, &answer.to_string())
}

fn window(env: &JNIEnv<'_>, surface: &JObject<'_>) -> Result<Window, Failure> {
    let window = unsafe { Window::from_surface(env.get_raw().cast(), surface.as_raw().cast()) };
    window.ok_or_else(|| Failure::new("no-window", "the surface was released"))
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_init(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    files: JString<'_>,
    native_libs: JString<'_>,
) -> jstring {
    let result = (|| {
        if CORE.get().is_none() {
            let core = Core::new(&text(&mut env, &files)?, &text(&mut env, &native_libs)?)?;
            let _ = CORE.set(core);
        }
        Ok(())
    })();
    outcome(&env, result)
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_call(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    method: JString<'_>,
    request: JString<'_>,
) -> jstring {
    let answer = (|| {
        let (method, request) = (text(&mut env, &method)?, text(&mut env, &request)?);
        Ok(core()?.call(&method, &request))
    })();
    let answer = answer.unwrap_or_else(|error: Failure| json!({ "error": error }).to_string());
    give(&env, &answer)
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_startSession(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    request: JString<'_>,
    surface: JObject<'_>,
    width: jint,
    height: jint,
    refresh: jint,
    phone: JString<'_>,
) -> jstring {
    let result = (|| {
        let request = serde_json::from_str(&text(&mut env, &request)?)
            .map_err(|error| Failure::new("bad-request", error))?;
        let phone = serde_json::from_str(&text(&mut env, &phone)?)
            .map_err(|error| Failure::new("bad-request", error))?;
        let panel = Panel {
            window: window(&env, &surface)?,
            size: (width, height),
            refresh,
        };
        let mut current = current();
        if current.is_some() {
            return Err(Failure::new("already-running", "a session is running"));
        }
        crate::preparation::stop();
        let session = Session::start(core()?, request, panel, phone)?;
        *current = Some(Arc::new(session));
        Ok(())
    })();
    outcome(&env, result)
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_nextEvent(
    env: JNIEnv<'_>,
    _: JObject<'_>,
    timeout: jint,
) -> jstring {
    let timeout = Duration::from_millis(u64::try_from(timeout).unwrap_or(0));
    let event = with(|session| session.next_event(timeout)).flatten();
    let event = event.map(|event| event.to_string()).unwrap_or_default();
    give(&env, &event)
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_cancelSession(
    _: JNIEnv<'_>,
    _: JObject<'_>,
) {
    with(Session::cancel);
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_prepareGame(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    request: JString<'_>,
    phone: JString<'_>,
) -> jstring {
    let result = (|| {
        let request = serde_json::from_str(&text(&mut env, &request)?)
            .map_err(|error| Failure::new("bad-request", error))?;
        let phone = serde_json::from_str(&text(&mut env, &phone)?)
            .map_err(|error| Failure::new("bad-request", error))?;
        if current().is_some() {
            return Err(Failure::new("already-running", "a session is running"));
        }
        crate::preparation::run(core()?, request, &phone).map(drop)
    })();
    outcome(&env, result)
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_preparation(
    env: JNIEnv<'_>,
    _: JObject<'_>,
) -> jstring {
    give(&env, &crate::preparation::progress().to_string())
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_stopPreparing(
    _: JNIEnv<'_>,
    _: JObject<'_>,
) {
    crate::preparation::stop();
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_skipShaders(
    _: JNIEnv<'_>,
    _: JObject<'_>,
) {
    with(Session::skip_shaders);
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_keepSaves(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    of_cloud: jboolean,
) {
    let keep = if of_cloud != 0 {
        Keep::Cloud
    } else {
        Keep::Here
    };
    with(|session| session.keep_saves(keep));
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_openTaskManager(
    env: JNIEnv<'_>,
    _: JObject<'_>,
) -> jstring {
    let result = with(Session::open_task_manager).unwrap_or(Ok(()));
    outcome(&env, result.map_err(Failure::from))
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_limitFrameRate(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    limit: jint,
    refresh: jint,
) {
    let positive = |value| u32::try_from(value).unwrap_or(0);
    let rate = FrameRate {
        limit: positive(limit),
        refresh: positive(refresh),
    };
    with(|session| session.display.limit_frame_rate(rate));
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_hasNpu(
    _: JNIEnv<'_>,
    _: JObject<'_>,
) -> jboolean {
    const PATIENCE: Duration = Duration::from_millis(1500);
    static ANSWER: OnceLock<bool> = OnceLock::new();
    let answer = ANSWER.get_or_init(|| {
        let (tell, told) = mpsc::channel();
        let asked = thread::Builder::new()
            .name("directec-npu".into())
            .spawn(move || tell.send(directec_npu::is_there()));
        asked.is_ok() && told.recv_timeout(PATIENCE).unwrap_or(false)
    });
    (*answer).into()
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_finishImages(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    images: jint,
    flow: jint,
) {
    let finishing = Finishing {
        images: u32::try_from(images).unwrap_or(1).clamp(1, 3),
        flow: u32::try_from(flow).unwrap_or(60).clamp(20, 100),
    };
    with(|session| session.display.finish_images(finishing));
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_chooseUpscaler(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    model: JString<'_>,
) {
    let chosen = text(&mut env, &model).map(|name| serde_json::from_value(json!(name)));
    if let Ok(Ok(dlss)) = chosen {
        with(|session| session.choose_upscaler(dlss));
    }
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_upscaler(
    env: JNIEnv<'_>,
    _: JObject<'_>,
) -> jstring {
    let answered = with(|session| session.upscaler()).flatten();
    give(&env, &json!(answered).to_string())
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_showMenu(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    is_shown: jboolean,
) {
    with(|session| session.display.show_menu(is_shown != 0));
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_closeSession(
    _: JNIEnv<'_>,
    _: JObject<'_>,
) {
    let session = current().take();
    drop(session);
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_attachWindow(
    env: JNIEnv<'_>,
    _: JObject<'_>,
    surface: JObject<'_>,
    width: jint,
    height: jint,
) -> jstring {
    let result = window(&env, &surface).map(|window| {
        with(|session| session.display.attach(window, (width, height)));
    });
    outcome(&env, result)
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_resizeWindow(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    width: jint,
    height: jint,
) {
    with(|session| session.display.resize((width, height)));
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_detachWindow(
    _: JNIEnv<'_>,
    _: JObject<'_>,
) {
    with(|session| session.display.detach());
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_smoothness(
    env: JNIEnv<'_>,
    _: JObject<'_>,
) -> jstring {
    let smoothness = with(|session| session.display.smoothness()).unwrap_or_default();
    let answer = json!({
        "fps": smoothness.fps,
        "one_percent_low": smoothness.one_percent_low,
        "worst_ms": smoothness.worst_ms,
    });
    give(&env, &answer.to_string())
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_log(
    env: JNIEnv<'_>,
    _: JObject<'_>,
    after: jlong,
    limit: jint,
) -> jstring {
    let after = u64::try_from(after).unwrap_or(0);
    let limit = usize::try_from(limit).unwrap_or(0);
    let log = with(|session| session.log(after, limit)).unwrap_or(Value::Null);
    give(&env, &log.to_string())
}

fn input(event: InputEvent, time: jlong) {
    with(|session| session.display.input(event, time as u32));
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_pointerMotion(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    x: jfloat,
    y: jfloat,
    time: jlong,
) {
    with(|session| {
        if let Some((x, y)) = session.display.to_monitor(x.into(), y.into()) {
            let event = InputEvent::PointerMotion { x, y };
            session.display.input(event, time as u32);
        }
    });
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_pointerDelta(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    dx: jfloat,
    dy: jfloat,
    time: jlong,
) {
    let event = InputEvent::PointerDelta {
        dx: dx.into(),
        dy: dy.into(),
    };
    input(event, time);
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_pointerButton(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    button: jint,
    is_pressed: jboolean,
    time: jlong,
) {
    let event = InputEvent::PointerButton {
        button: button as u32,
        pressed: is_pressed != 0,
    };
    input(event, time);
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_pointerScroll(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    dx: jfloat,
    dy: jfloat,
    time: jlong,
) {
    let event = InputEvent::PointerScroll {
        dx: dx.into(),
        dy: dy.into(),
    };
    input(event, time);
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_key(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    code: jint,
    is_pressed: jboolean,
    time: jlong,
) {
    let event = InputEvent::Key {
        code: code as u32,
        pressed: is_pressed != 0,
    };
    input(event, time);
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_commitText(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    string: JString<'_>,
) {
    if let Ok(string) = text(&mut env, &string) {
        with(|session| session.display.commit_text(string));
    }
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_setClipboard(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    string: JString<'_>,
) {
    if let Ok(string) = text(&mut env, &string) {
        with(|session| session.display.set_clipboard(string));
    }
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_releaseKeys(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    time: jlong,
) {
    with(|session| session.display.release_keys(time as u32));
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_touch(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    action: jint,
    finger: jint,
    x: jfloat,
    y: jfloat,
    time: jlong,
) {
    with(|session| {
        let event = if action == 1 {
            InputEvent::TouchUp { finger }
        } else {
            let Some((x, y)) = session.display.to_monitor(x.into(), y.into()) else {
                return;
            };
            if action == 0 {
                InputEvent::TouchDown { finger, x, y }
            } else {
                InputEvent::TouchMotion { finger, x, y }
            }
        };
        session.display.input(event, time as u32);
    });
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_tellTouch(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    action: jint,
    finger: jint,
    x: jint,
    y: jint,
    time: jlong,
) {
    let action = match action {
        0 => "down",
        1 => "up",
        2 => "move",
        _ => "cancel",
    };
    tell!(
        "touch",
        now = action,
        finger = finger,
        x = x,
        y = y,
        at_ms = time
    );
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_tellKey(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    code: jint,
    is_pressed: jboolean,
    time: jlong,
) {
    tell!("key", code = code, down = is_pressed != 0, at_ms = time);
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_gamepad(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    slot: jint,
    vendor: jint,
    product: jint,
    version: jint,
    buttons: jint,
    axes: JShortArray<'_>,
    name: JString<'_>,
) {
    let mut values = [0; axis::COUNT];
    let Ok(name) = text(&mut env, &name) else {
        return;
    };
    if env.get_short_array_region(&axes, 0, &mut values).is_err() {
        return;
    }
    let pad = Pad {
        vendor: vendor as u16,
        product: product as u16,
        version: version as u16,
        buttons: buttons as u32,
        axes: values,
        name,
    };
    let slot = usize::try_from(slot).unwrap_or(usize::MAX);
    if directec_flux::is_on() {
        let mut pace = PACE.lock().unwrap_or_else(PoisonError::into_inner);
        if pace.lets(slot, &pad, Instant::now()) {
            tell!(
                "pad",
                slot = slot,
                buttons = pad.buttons,
                axes = Told::Raw(&format!("{:?}", pad.axes))
            );
        }
    }
    with(|session| {
        session.pads.update(slot, Some(pad));
    });
}

#[no_mangle]
extern "system" fn Java_io_github_spetnaz971_directec_core_NativeCore_gamepadGone(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    slot: jint,
) {
    let slot = usize::try_from(slot).unwrap_or(usize::MAX);
    with(|session| session.pads.update(slot, None));
}
