// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use super::{Compositor, Presenter};
use crate::scene::SurfaceId;
use wayland_server::Resource;

#[derive(Default)]
pub(super) struct Exclusive {
    is_on: bool,
    lets_one_in: bool,
    waiting: Vec<SurfaceId>,
}

impl<P: Presenter> Compositor<P> {
    pub(super) fn set_exclusive(&mut self, is_on: bool) {
        self.exclusive.is_on = is_on;
    }

    pub(super) fn let_one_window_in(&mut self) {
        self.exclusive.lets_one_in = true;
    }

    fn is_fullscreen(&self, id: SurfaceId) -> bool {
        (self.surfaces.get(&id))
            .and_then(|surface| surface.shell.as_ref())
            .is_some_and(|window| window.fullscreen)
    }

    pub(super) fn respect_the_game(&mut self, id: SurfaceId, is_menu: bool) {
        if !self.exclusive.is_on {
            return;
        }
        let front = self.scene.active();
        let Some(front) =
            front.filter(|&front| self.is_fullscreen(front) && self.scene.is_game(front))
        else {
            return;
        };
        let owner = |id| self.surfaces.get(&id).map(|surface| surface.resource.id());
        let (Some(game), Some(other)) = (owner(front), owner(id)) else {
            return;
        };
        if game.same_client_as(&other) {
            return;
        }
        if !is_menu && std::mem::take(&mut self.exclusive.lets_one_in) {
            return;
        }
        self.scene.lower(id, front);
        self.exclusive.waiting.push(id);
    }

    pub(super) fn bring_the_next_game(&mut self) {
        let mut waiting = std::mem::take(&mut self.exclusive.waiting);
        waiting.retain(|&id| {
            let is_next = self.is_fullscreen(id) || self.scene.is_game(id);
            if is_next {
                self.scene.raise(id);
            }
            !is_next && self.scene.has_role(id)
        });
        self.exclusive.waiting = waiting;
    }
}
