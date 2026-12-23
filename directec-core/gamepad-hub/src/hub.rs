// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The side of the application.

use crate::protocol::{Pad, Rumble, Update, MAX_MESSAGE, SLOTS};
use rustix::event::{eventfd, poll, EventfdFlags, PollFd, PollFlags};
use rustix::io::Errno;
use rustix::net::{
    accept_with, bind, listen, recv, send, socket_with, AddressFamily, RecvFlags, SendFlags,
    SocketAddrUnix, SocketFlags, SocketType,
};
use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

struct Client {
    socket: Arc<OwnedFd>,
    /// Missed a message: gets the complete state as soon as it reads again.
    is_late: bool,
}

#[derive(Default)]
struct State {
    pads: [Option<Pad>; SLOTS],
    clients: Vec<Client>,
    is_over: bool,
}

struct Shared {
    state: Mutex<State>,
    wake: OwnedFd,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wake(&self) {
        // Only fails when the counter is full, which wakes the thread as well.
        let _ = rustix::io::write(&self.wake, &1u64.to_ne_bytes());
    }
}

/// Keeps the state of the controllers and serves it to any number of programs.
pub struct Hub {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Hub {
    /// Listens at `path`. `on_rumble` is called from another thread.
    pub fn new(path: &Path, on_rumble: impl Fn(Rumble) + Send + 'static) -> io::Result<Self> {
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let flags = SocketFlags::CLOEXEC | SocketFlags::NONBLOCK;
        let listener = socket_with(AddressFamily::UNIX, SocketType::SEQPACKET, flags, None)?;
        bind(&listener, &SocketAddrUnix::new(path)?)?;
        listen(&listener, 4)?;
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            wake: eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?,
        });
        let thread = std::thread::Builder::new()
            .name("directec-pads".into())
            .spawn({
                let shared = shared.clone();
                move || while serve(&listener, &shared, &on_rumble).is_ok() {}
            })?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Connects a controller, changes its state, or disconnects it.
    pub fn update(&self, slot: usize, pad: Option<Pad>) {
        let mut state = self.shared.state();
        let Some(current) = state.pads.get_mut(slot) else {
            return;
        };
        if *current == pad {
            return;
        }
        current.clone_from(&pad);
        let message = Update {
            slot: slot as u8,
            pad,
        }
        .encode();
        let mut is_someone_late = false;
        for client in &mut state.clients {
            // The thread takes care of the broken and slow ones.
            client.is_late |= send(&client.socket, &message, SendFlags::NOSIGNAL).is_err();
            is_someone_late |= client.is_late;
        }
        drop(state);
        if is_someone_late {
            self.shared.wake();
        }
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        self.shared.state().is_over = true;
        self.shared.wake();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Sends the complete state. `false` when the client does not read.
fn send_all(socket: &OwnedFd, pads: &[Option<Pad>; SLOTS]) -> bool {
    pads.iter().enumerate().all(|(slot, pad)| {
        let update = Update {
            slot: slot as u8,
            pad: pad.clone(),
        };
        send(socket, &update.encode(), SendFlags::NOSIGNAL).is_ok()
    })
}

/// Waits for something and handles it. An error ends the thread.
fn serve(listener: &OwnedFd, shared: &Shared, on_rumble: &impl Fn(Rumble)) -> Result<(), Errno> {
    let clients: Vec<(Arc<OwnedFd>, bool)> = {
        let state = shared.state();
        if state.is_over {
            return Err(Errno::SHUTDOWN);
        }
        let clients = state.clients.iter();
        clients.map(|c| (c.socket.clone(), c.is_late)).collect()
    };
    let mut fds = vec![
        PollFd::new(&shared.wake, PollFlags::IN),
        PollFd::new(listener, PollFlags::IN),
    ];
    for (socket, is_late) in &clients {
        let writable = if *is_late {
            PollFlags::OUT
        } else {
            PollFlags::empty()
        };
        fds.push(PollFd::new(socket, PollFlags::IN | writable));
    }
    match poll(&mut fds, None) {
        Err(Errno::INTR) => return Ok(()),
        result => result?,
    };
    let events: Vec<PollFlags> = fds.iter().map(PollFd::revents).collect();

    if !events[0].is_empty() {
        let _ = rustix::io::read(&shared.wake, &mut [0; 8]);
    }
    let mut gone = Vec::new();
    for ((socket, _), events) in clients.iter().zip(&events[2..]) {
        if events.contains(PollFlags::OUT) {
            let mut state = shared.state();
            let is_late = !send_all(socket, &state.pads);
            let mut all = state.clients.iter_mut();
            if let Some(client) = all.find(|client| Arc::ptr_eq(&client.socket, socket)) {
                client.is_late = is_late;
            }
        }
        if events.intersects(PollFlags::IN | PollFlags::HUP | PollFlags::ERR) {
            let mut message = [0; MAX_MESSAGE];
            match recv(socket, &mut message[..], RecvFlags::DONTWAIT) {
                Ok((_, 0)) => gone.push(socket),
                Ok((_, length)) => {
                    if let Some(rumble) = Rumble::decode(&message[..length]) {
                        on_rumble(rumble);
                    }
                }
                Err(Errno::AGAIN | Errno::INTR) => {}
                Err(_) => gone.push(socket),
            }
        }
    }
    let mut state = shared.state();
    state
        .clients
        .retain(|client| !gone.iter().any(|gone| Arc::ptr_eq(gone, &client.socket)));
    if !events[1].is_empty() {
        // The client may have changed its mind meanwhile.
        if let Ok(socket) = accept_with(listener, SocketFlags::CLOEXEC | SocketFlags::NONBLOCK) {
            let is_late = !send_all(&socket, &state.pads);
            state.clients.push(Client {
                socket: Arc::new(socket),
                is_late,
            });
        }
    }
    Ok(())
}
