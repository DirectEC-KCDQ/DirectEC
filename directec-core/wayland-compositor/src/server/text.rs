// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Text of the on-screen keyboard, which has no keys for it.

use super::pointer::global;
use super::{Compositor, Presenter};
use wayland_protocols::wp::text_input::zv3::server::{
    zwp_text_input_manager_v3::{self, ZwpTextInputManagerV3},
    zwp_text_input_v3::{self, ZwpTextInputV3},
};
use wayland_server::protocol::wl_surface::WlSurface;
use wayland_server::{
    backend::ClientId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
};

/// A Wayland message holds four thousand bytes at most.
const PIECE: usize = 1024;

pub(super) struct TextInput {
    resource: ZwpTextInputV3,
    /// Asked for, until the client commits it.
    is_wanted: bool,
    is_enabled: bool,
    /// Requests committed, which `done` has to repeat.
    commits: u32,
}

/// Cuts between characters, and leaves out what Wayland cannot carry.
fn pieces(text: &str) -> Vec<String> {
    let mut pieces = vec![String::new()];
    for character in text.chars().filter(|&character| character != '\0') {
        if pieces
            .last()
            .is_some_and(|piece| piece.len() + character.len_utf8() > PIECE)
        {
            pieces.push(String::new());
        }
        if let Some(piece) = pieces.last_mut() {
            piece.push(character);
        }
    }
    pieces.retain(|piece| !piece.is_empty());
    pieces
}

impl<P: Presenter> Compositor<P> {
    fn text_inputs_of(&mut self, surface: &WlSurface) -> impl Iterator<Item = &mut TextInput> {
        let surface = surface.id();
        self.seat
            .text_inputs
            .iter_mut()
            .filter(move |input| input.resource.id().same_client_as(&surface))
    }

    pub(super) fn enter_text_inputs(&mut self, surface: &WlSurface) {
        for input in self.text_inputs_of(surface) {
            input.resource.enter(surface);
        }
    }

    pub(super) fn leave_text_inputs(&mut self, surface: &WlSurface) {
        for input in self.text_inputs_of(surface) {
            input.resource.leave(surface);
            (input.is_wanted, input.is_enabled) = (false, false);
        }
    }

    pub(super) fn commit_text(&mut self, text: &str) {
        let Some(surface) = self.surface(self.seat.keyboard_focus) else {
            return;
        };
        for input in self.text_inputs_of(&surface) {
            if !input.is_enabled {
                continue;
            }
            for piece in pieces(text) {
                input.resource.commit_string(Some(piece));
                input.resource.done(input.commits);
            }
        }
    }
}

global!(ZwpTextInputManagerV3);

impl<P: Presenter> Dispatch<ZwpTextInputManagerV3, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ZwpTextInputManagerV3,
        request: zwp_text_input_manager_v3::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let zwp_text_input_manager_v3::Request::GetTextInput { id, .. } = request {
            let resource = init.init(id, ());
            let focus = state.surface(state.seat.keyboard_focus);
            if let Some(surface) =
                focus.filter(|surface| surface.id().same_client_as(&resource.id()))
            {
                resource.enter(&surface);
            }
            state.seat.text_inputs.push(TextInput {
                resource,
                is_wanted: false,
                is_enabled: false,
                commits: 0,
            });
        }
    }
}

impl<P: Presenter> Dispatch<ZwpTextInputV3, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &ZwpTextInputV3,
        request: zwp_text_input_v3::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let inputs = &mut state.seat.text_inputs;
        let Some(input) = inputs.iter_mut().find(|input| input.resource == *resource) else {
            return;
        };
        match request {
            zwp_text_input_v3::Request::Enable => input.is_wanted = true,
            zwp_text_input_v3::Request::Disable => input.is_wanted = false,
            zwp_text_input_v3::Request::Commit => {
                input.commits = input.commits.wrapping_add(1);
                input.is_enabled = input.is_wanted;
            }
            // Android places its keyboard without knowing where the text goes.
            _ => {}
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, resource: &ZwpTextInputV3, (): &()) {
        let inputs = &mut state.seat.text_inputs;
        inputs.retain(|input| input.resource != *resource);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_are_cut_between_characters() {
        assert!(pieces("\0").is_empty());
        assert_eq!(pieces("é\0à"), ["éà"]);
        // Three bytes each, which do not divide the size of a piece.
        let text = "€".repeat(1000);
        let pieces = pieces(&text);
        assert!(pieces.iter().all(|piece| piece.len() <= PIECE));
        assert_eq!(pieces.concat(), text);
    }
}
