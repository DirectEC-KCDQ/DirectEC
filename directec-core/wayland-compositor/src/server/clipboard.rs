// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Texts copied and pasted between Windows and Android.
//!
//! A program says which types of data it holds; whoever pastes opens a pipe, which the
//! program fills. Nothing here waits for the other end of a pipe: it may never answer.

use super::pointer::global;
use super::{Compositor, Presenter};
use rustix::pipe::{pipe_with, PipeFlags};
use std::fs::File;
use std::io::Write;
use std::os::fd::{AsFd, OwnedFd};
use std::sync::{Arc, Mutex, PoisonError};
use wayland_protocols_wlr::data_control::v1::server::{
    zwlr_data_control_device_v1::{self, ZwlrDataControlDeviceV1},
    zwlr_data_control_manager_v1::{self, ZwlrDataControlManagerV1},
    zwlr_data_control_offer_v1::{self, ZwlrDataControlOfferV1},
    zwlr_data_control_source_v1::{self, ZwlrDataControlSourceV1},
};
use wayland_server::{
    backend::ClientId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
};

/// The type of texts, as Wine names it.
const TEXT: &str = "text/plain;charset=utf-8";

/// Who holds what was copied last.
#[derive(Clone, Default)]
pub(super) enum Selection {
    #[default]
    Nothing,
    Phone(Arc<str>),
    Program(ZwlrDataControlSourceV1),
}

/// Types of data that a program announced for its source.
type Types = Mutex<Vec<String>>;

impl Selection {
    fn types(&self) -> Vec<String> {
        match self {
            Self::Nothing => Vec::new(),
            Self::Phone(_) => vec![TEXT.into()],
            Self::Program(source) => source.data::<Types>().map_or_else(Vec::new, |types| {
                types.lock().unwrap_or_else(PoisonError::into_inner).clone()
            }),
        }
    }

    fn write(&self, kind: &str, pipe: OwnedFd) {
        match self {
            Self::Phone(text) if kind == TEXT => {
                let text = text.clone();
                // Ends when the program has read all, or closed its end. Without a thread, the
                // program reads an empty text.
                let _ = std::thread::Builder::new()
                    .name("directec-paste".into())
                    .spawn(move || File::from(pipe).write_all(text.as_bytes()));
            }
            Self::Program(source) => source.send(kind.into(), pipe.as_fd()),
            Self::Nothing | Self::Phone(_) => {}
        }
    }
}

#[derive(Default)]
pub(super) struct Clipboard {
    selection: Selection,
    devices: Vec<ZwlrDataControlDeviceV1>,
    /// Where the text that a program copied last arrives.
    copied: Option<OwnedFd>,
}

impl<P: Presenter> Compositor<P> {
    pub(super) fn set_clipboard(&mut self, text: &str) {
        self.select(Selection::Phone(text.into()));
    }

    pub(super) fn take_copied(&mut self) -> Option<OwnedFd> {
        self.clipboard.copied.take()
    }

    fn select(&mut self, selection: Selection) {
        let former = std::mem::replace(&mut self.clipboard.selection, selection);
        match (&former, &self.clipboard.selection) {
            (Selection::Program(former), Selection::Program(new)) if former == new => {}
            (Selection::Program(former), _) => former.cancelled(),
            _ => {}
        }
        for device in &self.clipboard.devices {
            self.offer(device);
        }
    }

    /// Tells a program what it may paste.
    fn offer(&self, device: &ZwlrDataControlDeviceV1) {
        let selection = &self.clipboard.selection;
        let types = selection.types();
        let client = device.client().filter(|_| !types.is_empty());
        let offer = client.and_then(|client| {
            client
                .create_resource::<ZwlrDataControlOfferV1, _, Self>(
                    &self.handle,
                    device.version(),
                    selection.clone(),
                )
                .ok()
        });
        if let Some(offer) = &offer {
            device.data_offer(offer);
            for kind in types {
                offer.offer(kind);
            }
        }
        device.selection(offer.as_ref());
    }

    /// Asks for the text of a program, for Android.
    fn copy(&mut self) {
        let selection = &self.clipboard.selection;
        if !selection.types().iter().any(|kind| kind == TEXT) {
            return;
        }
        if let Ok((copied, pipe)) = pipe_with(PipeFlags::CLOEXEC) {
            selection.write(TEXT, pipe);
            self.clipboard.copied = Some(copied);
        }
    }
}

global!(ZwlrDataControlManagerV1);

impl<P: Presenter> Dispatch<ZwlrDataControlManagerV1, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ZwlrDataControlManagerV1,
        request: zwlr_data_control_manager_v1::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            zwlr_data_control_manager_v1::Request::CreateDataSource { id } => {
                init.init(id, Types::default());
            }
            zwlr_data_control_manager_v1::Request::GetDataDevice { id, .. } => {
                let device = init.init(id, ());
                state.offer(&device);
                state.clipboard.devices.push(device);
            }
            _ => {}
        }
    }
}

impl<P: Presenter> Dispatch<ZwlrDataControlDeviceV1, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ZwlrDataControlDeviceV1,
        request: zwlr_data_control_device_v1::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let zwlr_data_control_device_v1::Request::SetSelection { source } = request {
            state.select(source.map_or(Selection::Nothing, Selection::Program));
            state.copy();
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, resource: &ZwlrDataControlDeviceV1, (): &()) {
        state.clipboard.devices.retain(|device| device != resource);
    }
}

impl<P: Presenter> Dispatch<ZwlrDataControlSourceV1, Types> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ZwlrDataControlSourceV1,
        request: zwlr_data_control_source_v1::Request,
        types: &Types,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let zwlr_data_control_source_v1::Request::Offer { mime_type } = request {
            let mut types = types.lock().unwrap_or_else(PoisonError::into_inner);
            types.push(mime_type);
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, resource: &ZwlrDataControlSourceV1, _: &Types) {
        if matches!(&state.clipboard.selection, Selection::Program(source) if source == resource) {
            state.clipboard.selection = Selection::Nothing;
            for device in &state.clipboard.devices {
                state.offer(device);
            }
        }
    }
}

impl<P: Presenter> Dispatch<ZwlrDataControlOfferV1, Selection> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ZwlrDataControlOfferV1,
        request: zwlr_data_control_offer_v1::Request,
        selection: &Selection,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let zwlr_data_control_offer_v1::Request::Receive { mime_type, fd } = request {
            selection.write(&mime_type, fd);
        }
    }
}
