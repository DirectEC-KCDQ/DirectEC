// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Windows, their stacking and their geometry.
//!
//! Coordinates are those of the virtual monitor announced to Wine. [`Fit`]
//! converts them to the pixels of the phone.
//!
//! A game always fills the monitor, even the one that opens in a window: see [`Zoom`].

use std::collections::HashMap;

pub type SurfaceId = u64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        let inside = |value: f64, start: i32, length: i32| {
            value >= f64::from(start) && value < f64::from(start) + f64::from(length)
        };
        inside(x, self.x, self.width) && inside(y, self.y, self.height)
    }

    fn intersects(&self, other: &Self) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }
}

/// Part of a buffer, in its own pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Visible content of a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Content {
    /// Size on the monitor.
    pub width: i32,
    pub height: i32,
    pub crop: Crop,
}

impl Content {
    /// Applies the rules of `wl_surface.set_buffer_scale` and `wp_viewport`.
    /// `None` when they are inconsistent, a protocol error for the client.
    pub fn new(
        buffer: (i32, i32),
        scale: i32,
        source: Option<Crop>,
        destination: Option<(i32, i32)>,
    ) -> Option<Self> {
        let (width, height) = buffer;
        if width <= 0 || height <= 0 || scale <= 0 {
            return None;
        }
        let scale = f64::from(scale);
        let full = Crop {
            x: 0.0,
            y: 0.0,
            width: f64::from(width),
            height: f64::from(height),
        };
        let crop = source.map_or(full, |source| Crop {
            x: source.x * scale,
            y: source.y * scale,
            width: source.width * scale,
            height: source.height * scale,
        });
        let valid = crop.x >= 0.0
            && crop.y >= 0.0
            && crop.width > 0.0
            && crop.height > 0.0
            && crop.x + crop.width <= full.width
            && crop.y + crop.height <= full.height;
        if !valid {
            return None;
        }
        let (width, height) = destination.unwrap_or((
            (crop.width / scale).round() as i32,
            (crop.height / scale).round() as i32,
        ));
        (width > 0 && height > 0).then_some(Self {
            width,
            height,
            crop,
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Role {
    #[default]
    None,
    Toplevel,
    Popup {
        parent: SurfaceId,
        x: i32,
        y: i32,
    },
    Subsurface {
        parent: SurfaceId,
        x: i32,
        y: i32,
    },
}

#[derive(Debug, Default)]
pub struct Surface {
    role: Role,
    pub content: Option<Content>,
    /// Whether the graphics processor draws it, as the view of a game.
    pub is_view: bool,
    /// Part of the surface that is the window, without shadows.
    pub window: Option<Rect>,
    /// `None` accepts input everywhere.
    pub input: Option<Vec<Rect>>,
    /// Subsurfaces from bottom to top. The surface's own content is drawn
    /// between those `below` and the others.
    children: Vec<SurfaceId>,
    below: usize,
}

/// One image to display.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
    pub surface: SurfaceId,
    pub crop: Crop,
    pub target: Rect,
}

/// Where a surface is on the monitor, and its own size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    /// The part that the pointer can reach.
    pub visible: Rect,
    target: Rect,
    size: (i32, i32),
}

impl Area {
    fn scale(&self) -> (f64, f64) {
        let ratio = |target: i32, size: i32| f64::from(target.max(1)) / f64::from(size.max(1));
        (
            ratio(self.target.width, self.size.0),
            ratio(self.target.height, self.size.1),
        )
    }

    /// Converts a point of the monitor, even outside of the surface.
    pub fn to_surface(&self, x: f64, y: f64) -> (f64, f64) {
        let scale = self.scale();
        (
            (x - f64::from(self.target.x)) / scale.0,
            (y - f64::from(self.target.y)) / scale.1,
        )
    }

    pub fn to_monitor(&self, x: f64, y: f64) -> (f64, f64) {
        let scale = self.scale();
        (
            f64::from(self.target.x) + x * scale.0,
            f64::from(self.target.y) + y * scale.1,
        )
    }

    /// A part of the surface, on the monitor.
    pub fn part(&self, part: &Rect) -> Rect {
        let (left, top) = self.to_monitor(f64::from(part.x), f64::from(part.y));
        let (right, bottom) = self.to_monitor(
            f64::from(part.x) + f64::from(part.width),
            f64::from(part.y) + f64::from(part.height),
        );
        between(left, top, right, bottom)
    }
}

/// Edges are rounded, not sizes: what touches keeps touching.
fn between(left: f64, top: f64, right: f64, bottom: f64) -> Rect {
    let [left, top, right, bottom] = [left, top, right, bottom].map(|edge| edge.round() as i32);
    Rect::new(
        left,
        top,
        right.saturating_sub(left),
        bottom.saturating_sub(top),
    )
}

/// A layer that may only be there for the pointer.
struct Placed {
    layer: Layer,
    /// For the frame of a game, what takes its place on the monitor.
    hidden_by: Option<Rect>,
}

/// Makes the view of a game as big as the monitor, without distorting it. The frame of its
/// window is not displayed, nor are the windows behind it. It still receives the pointer: Wine
/// lets what happens on the view reach it.
struct Zoom {
    /// Place of the window in the stack.
    index: usize,
    window: SurfaceId,
    view: Rect,
    fit: Fit,
}

impl Zoom {
    fn apply(&self, rect: Rect) -> Rect {
        self.fit.to_display(Rect::new(
            rect.x - self.view.x,
            rect.y - self.view.y,
            rect.width,
            rect.height,
        ))
    }
}

#[derive(Debug)]
pub struct Scene {
    monitor: (i32, i32),
    surfaces: HashMap<SurfaceId, Surface>,
    /// Toplevels and popups from bottom to top.
    stack: Vec<SurfaceId>,
    pointer: (f64, f64),
    /// Image of the pointer, with the point of it that designates.
    cursor: Option<(SurfaceId, (i32, i32))>,
}

impl Scene {
    pub fn new(monitor: (i32, i32)) -> Self {
        Self {
            monitor,
            surfaces: HashMap::new(),
            stack: Vec::new(),
            pointer: (0.0, 0.0),
            cursor: None,
        }
    }

    pub fn monitor(&self) -> (i32, i32) {
        self.monitor
    }

    pub fn add(&mut self, id: SurfaceId) {
        self.surfaces.insert(id, Surface::default());
    }

    pub fn get_mut(&mut self, id: SurfaceId) -> Option<&mut Surface> {
        self.surfaces.get_mut(&id)
    }

    pub fn remove(&mut self, id: SurfaceId) {
        self.clear_role(id);
        self.surfaces.remove(&id);
        self.cursor = self.cursor.filter(|&(cursor, _)| cursor != id);
    }

    pub fn move_pointer(&mut self, x: f64, y: f64) {
        self.pointer = (x, y);
    }

    pub fn set_cursor(&mut self, cursor: Option<(SurfaceId, (i32, i32))>) {
        self.cursor = cursor;
    }

    pub fn has_cursor(&self) -> bool {
        self.cursor.is_some()
    }

    /// Takes a surface off the screen. Its children stay attached to it.
    pub fn clear_role(&mut self, id: SurfaceId) {
        self.stack.retain(|&other| other != id);
        let Some(surface) = self.surfaces.get_mut(&id) else {
            return;
        };
        let role = std::mem::replace(&mut surface.role, Role::None);
        if let Role::Subsurface { parent, .. } = role {
            self.detach(parent, id);
        }
    }

    fn detach(&mut self, parent: SurfaceId, child: SurfaceId) -> Option<usize> {
        let parent = self.surfaces.get_mut(&parent)?;
        let index = parent.children.iter().position(|&id| id == child)?;
        parent.children.remove(index);
        if index < parent.below {
            parent.below -= 1;
        }
        Some(index)
    }

    pub fn has_role(&self, id: SurfaceId) -> bool {
        self.surfaces
            .get(&id)
            .is_some_and(|surface| surface.role != Role::None)
    }

    pub fn set_toplevel(&mut self, id: SurfaceId) {
        self.set_window_role(id, Role::Toplevel);
    }

    /// `x` and `y` are relative to the window of `parent`.
    pub fn set_popup(&mut self, id: SurfaceId, parent: SurfaceId, x: i32, y: i32) {
        self.set_window_role(id, Role::Popup { parent, x, y });
    }

    pub fn move_popup(&mut self, id: SurfaceId, new_x: i32, new_y: i32) {
        if let Some(Surface {
            role: Role::Popup { x, y, .. },
            ..
        }) = self.surfaces.get_mut(&id)
        {
            (*x, *y) = (new_x, new_y);
        }
    }

    fn set_window_role(&mut self, id: SurfaceId, role: Role) {
        if let Some(surface) = self.surfaces.get_mut(&id) {
            surface.role = role;
            self.raise(id);
        }
    }

    /// Returns `false` if this would make a surface its own ancestor.
    pub fn set_subsurface(&mut self, id: SurfaceId, parent: SurfaceId) -> bool {
        let mut ancestor = Some(parent);
        while let Some(current) = ancestor {
            if current == id {
                return false;
            }
            ancestor = match self.surfaces.get(&current).map(|surface| surface.role) {
                Some(Role::Subsurface { parent, .. }) => Some(parent),
                _ => None,
            };
        }
        if !self.surfaces.contains_key(&id) || !self.surfaces.contains_key(&parent) {
            return false;
        }
        self.clear_role(id);
        if let Some(surface) = self.surfaces.get_mut(&id) {
            surface.role = Role::Subsurface { parent, x: 0, y: 0 };
        }
        if let Some(parent) = self.surfaces.get_mut(&parent) {
            parent.children.push(id);
        }
        true
    }

    pub fn move_subsurface(&mut self, id: SurfaceId, new_x: i32, new_y: i32) {
        if let Some(Surface {
            role: Role::Subsurface { x, y, .. },
            ..
        }) = self.surfaces.get_mut(&id)
        {
            (*x, *y) = (new_x, new_y);
        }
    }

    /// Places a subsurface just above or below `reference`, a sibling or the
    /// parent. Returns `false` if it is neither.
    pub fn restack(&mut self, id: SurfaceId, reference: SurfaceId, above: bool) -> bool {
        let Some(Role::Subsurface { parent, .. }) = self.surfaces.get(&id).map(|s| s.role) else {
            return false;
        };
        let known = self
            .surfaces
            .get(&parent)
            .is_some_and(|p| p.children.contains(&reference));
        if id == reference || !(known || reference == parent) {
            return false;
        }
        self.detach(parent, id);
        let Some(parent_surface) = self.surfaces.get_mut(&parent) else {
            return false;
        };
        if reference == parent {
            parent_surface.children.insert(parent_surface.below, id);
            parent_surface.below += usize::from(!above);
        } else if let Some(index) = parent_surface
            .children
            .iter()
            .position(|&child| child == reference)
        {
            let is_below = index < parent_surface.below;
            parent_surface
                .children
                .insert(index + usize::from(above), id);
            parent_surface.below += usize::from(is_below);
        }
        true
    }

    /// Brings a window to the front, with the popups it owns.
    pub fn raise(&mut self, id: SurfaceId) {
        let owned: Vec<_> = self
            .stack
            .iter()
            .copied()
            .filter(|&other| other != id && self.is_owned_by(other, id))
            .collect();
        self.stack
            .retain(|other| *other != id && !owned.contains(other));
        self.stack.push(id);
        self.stack.extend(owned);
    }

    fn is_owned_by(&self, id: SurfaceId, owner: SurfaceId) -> bool {
        let mut current = id;
        // The depth is bounded in case a client builds a cycle of popups.
        for _ in 0..32 {
            match self.surfaces.get(&current).map(|surface| surface.role) {
                Some(Role::Popup { parent, .. }) if parent == owner => return true,
                Some(Role::Popup { parent, .. }) => current = parent,
                _ => return false,
            }
        }
        false
    }

    /// Topmost visible toplevel: the one receiving the keyboard.
    pub fn active(&self) -> Option<SurfaceId> {
        self.stack.iter().rev().copied().find(|id| {
            self.surfaces
                .get(id)
                .is_some_and(|surface| surface.role == Role::Toplevel && surface.content.is_some())
        })
    }

    /// Position of the surface origin on the monitor.
    fn origin(&self, id: SurfaceId, depth: u32) -> Option<(i32, i32)> {
        let surface = self.surfaces.get(&id)?;
        if depth > 32 {
            return None;
        }
        let content = surface.content?;
        let window = surface
            .window
            .unwrap_or(Rect::new(0, 0, content.width, content.height));
        match surface.role {
            // Windows are centred: Wayland does not tell where Wine wants them.
            // So are the fullscreen ones, smaller than the monitor when the game
            // asks for a screen of another shape.
            Role::Toplevel => Some((
                ((self.monitor.0 - window.width) / 2).max(0) - window.x,
                ((self.monitor.1 - window.height) / 2).max(0) - window.y,
            )),
            Role::Popup { parent, x, y } => {
                let (left, top) = self.origin(parent, depth + 1)?;
                let offset = self.surfaces.get(&parent)?.window.unwrap_or_default();
                Some((
                    left + offset.x + x - window.x,
                    top + offset.y + y - window.y,
                ))
            }
            Role::Subsurface { .. } | Role::None => None,
        }
    }

    /// Everything visible, from bottom to top.
    pub fn layers(&self) -> Vec<Layer> {
        let windows = self.windows().into_iter();
        let mut layers: Vec<_> = (windows.filter(|placed| placed.hidden_by.is_none()))
            .map(|placed| placed.layer)
            .collect();
        layers.extend(self.cursor_layer());
        layers
    }

    fn cursor_layer(&self) -> Option<Layer> {
        let (id, (x, y)) = self.cursor?;
        let content = self.surfaces.get(&id)?.content?;
        let origin =
            |position: f64, hotspot: i32| (position.floor() as i32).saturating_sub(hotspot);
        Some(Layer {
            surface: id,
            crop: content.crop,
            target: Rect::new(
                origin(self.pointer.0, x),
                origin(self.pointer.1, y),
                content.width,
                content.height,
            ),
        })
    }

    /// The front window that is a game: its view takes most of it, unlike the preview of a
    /// launcher, and is no smaller than the first screens of computers, unlike a tooltip.
    fn zoom(&self) -> Option<Zoom> {
        let area = |rect: Rect| i64::from(rect.width) * i64::from(rect.height);
        let windows = self.stack.iter().copied().enumerate().rev();
        windows.into_iter().find_map(|(index, window)| {
            let surface = self.surfaces.get(&window)?;
            if surface.role != Role::Toplevel {
                return None;
            }
            let mut layers = Vec::new();
            self.collect(window, self.origin(window, 0)?, &mut layers);
            let views = layers.iter().filter(|layer| {
                let surface = self.surfaces.get(&layer.surface);
                surface.is_some_and(|surface| surface.is_view)
            });
            let view = views.map(|layer| layer.target).max_by_key(|&r| area(r))?;
            let content = surface.content?;
            let whole = Rect::new(0, 0, content.width, content.height);
            let is_most = area(view) * 4 >= area(surface.window.unwrap_or(whole)) * 3;
            let is_screen = view.width >= 320 && view.height >= 200;
            (is_most && is_screen).then(|| Zoom {
                index,
                window,
                view,
                fit: Fit::new((view.width, view.height), self.monitor),
            })
        })
    }

    /// The surfaces of the windows, from bottom to top.
    fn windows(&self) -> Vec<Placed> {
        let zoom = self.zoom();
        let mut placed = Vec::new();
        for (index, &id) in self.stack.iter().enumerate() {
            if zoom.as_ref().is_some_and(|zoom| index < zoom.index) {
                continue;
            }
            let mut layers = Vec::new();
            if let Some(origin) = self.origin(id, 0) {
                self.collect(id, origin, &mut layers);
            }
            let zoom = (zoom.as_ref())
                .filter(|zoom| id == zoom.window || self.is_owned_by(id, zoom.window));
            placed.extend(layers.into_iter().map(|mut layer| {
                let mut hidden_by = None;
                if let Some(zoom) = zoom {
                    layer.target = zoom.apply(layer.target);
                    let surface = self.surfaces.get(&layer.surface);
                    let is_view = surface.is_some_and(|surface| surface.is_view);
                    let is_frame = layer.surface == zoom.window && !is_view;
                    hidden_by = is_frame.then(|| zoom.apply(zoom.view));
                }
                Placed { layer, hidden_by }
            }));
        }
        let monitor = Rect::new(0, 0, self.monitor.0, self.monitor.1);
        placed.retain(|placed| placed.layer.target.intersects(&monitor));
        placed
    }

    /// A subsurface without content hides its own subsurfaces.
    fn collect(&self, id: SurfaceId, (x, y): (i32, i32), layers: &mut Vec<Layer>) {
        let Some(surface) = self.surfaces.get(&id) else {
            return;
        };
        let Some(content) = surface.content else {
            return;
        };
        let own = Layer {
            surface: id,
            crop: content.crop,
            target: Rect::new(x, y, content.width, content.height),
        };
        for (index, &child) in surface.children.iter().enumerate() {
            if index == surface.below {
                layers.push(own);
            }
            if let Some(Role::Subsurface { x: dx, y: dy, .. }) =
                self.surfaces.get(&child).map(|surface| surface.role)
            {
                self.collect(child, (x + dx, y + dy), layers);
            }
        }
        if surface.children.len() <= surface.below {
            layers.push(own);
        }
    }

    fn area_of(&self, placed: &Placed) -> Option<Area> {
        let content = self.surfaces.get(&placed.layer.surface)?.content?;
        Some(Area {
            visible: placed.hidden_by.unwrap_or(placed.layer.target),
            target: placed.layer.target,
            size: (content.width, content.height),
        })
    }

    /// Where a window or a part of it is on the monitor.
    pub fn area(&self, id: SurfaceId) -> Option<Area> {
        let windows = self.windows();
        self.area_of(windows.iter().find(|placed| placed.layer.surface == id)?)
    }

    /// Surface under a point of the monitor.
    pub fn surface_at(&self, x: f64, y: f64) -> Option<(SurfaceId, Area)> {
        self.windows().iter().rev().find_map(|placed| {
            let area = self.area_of(placed)?;
            if !area.visible.contains(x, y) {
                return None;
            }
            let id = placed.layer.surface;
            let local = area.to_surface(x, y);
            let input = self.surfaces.get(&id)?.input.as_ref();
            input
                .is_none_or(|region| region.iter().any(|rect| rect.contains(local.0, local.1)))
                .then_some((id, area))
        })
    }
}

/// Placement of the virtual monitor on the phone, centred and undistorted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    scale: f64,
    left: f64,
    top: f64,
}

impl Fit {
    pub fn new(monitor: (i32, i32), display: (i32, i32)) -> Self {
        let ratio = |display: i32, monitor: i32| f64::from(display) / f64::from(monitor.max(1));
        let scale = ratio(display.0, monitor.0).min(ratio(display.1, monitor.1));
        let margin =
            |display: i32, monitor: i32| (f64::from(display) - f64::from(monitor) * scale) / 2.0;
        Self {
            scale,
            left: margin(display.0, monitor.0),
            top: margin(display.1, monitor.1),
        }
    }

    pub fn to_display(&self, rect: Rect) -> Rect {
        let edge = |value: i32, margin: f64| f64::from(value) * self.scale + margin;
        between(
            edge(rect.x, self.left),
            edge(rect.y, self.top),
            edge(rect.x + rect.width, self.left),
            edge(rect.y + rect.height, self.top),
        )
    }

    /// Converts a touch, `None` outside of the monitor.
    pub fn to_monitor(&self, x: f64, y: f64, monitor: (i32, i32)) -> Option<(f64, f64)> {
        let point = ((x - self.left) / self.scale, (y - self.top) / self.scale);
        Rect::new(0, 0, monitor.0, monitor.1)
            .contains(point.0, point.1)
            .then_some(point)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: SurfaceId = 1;
    const VIEW: SurfaceId = 2;
    const MENU: SurfaceId = 3;

    fn content(width: i32, height: i32) -> Option<Content> {
        Content::new((width, height), 1, None, None)
    }

    fn scene_with_game(width: i32, height: i32) -> Scene {
        let mut scene = Scene::new((1920, 1080));
        scene.add(GAME);
        scene.set_toplevel(GAME);
        scene.get_mut(GAME).unwrap().content = content(width, height);
        scene
    }

    fn targets(scene: &Scene) -> Vec<(SurfaceId, Rect)> {
        let layers = scene.layers();
        layers.iter().map(|l| (l.surface, l.target)).collect()
    }

    /// Surface under a point, with the point in its coordinates.
    fn under(scene: &Scene, x: f64, y: f64) -> Option<(SurfaceId, (f64, f64))> {
        let (id, area) = scene.surface_at(x, y)?;
        Some((id, area.to_surface(x, y)))
    }

    /// A game of 960 by 540 in a window with a title bar, as Wine displays it.
    fn scene_with_framed_game() -> Scene {
        let mut scene = scene_with_game(966, 572);
        scene.add(VIEW);
        scene.set_subsurface(VIEW, GAME);
        scene.move_subsurface(VIEW, 3, 29);
        let view = scene.get_mut(VIEW).unwrap();
        view.content = content(960, 540);
        view.is_view = true;
        view.input = Some(Vec::new());
        scene
    }

    #[test]
    fn a_game_in_a_window_fills_the_monitor_without_its_frame() {
        let mut scene = scene_with_framed_game();
        assert_eq!(targets(&scene), [(VIEW, Rect::new(0, 0, 1920, 1080))]);
        // A game of another shape is not distorted.
        scene.get_mut(VIEW).unwrap().content = content(720, 540);
        scene.get_mut(GAME).unwrap().content = content(726, 572);
        assert_eq!(targets(&scene), [(VIEW, Rect::new(240, 0, 1440, 1080))]);
    }

    #[test]
    fn what_a_game_opens_follows_it_and_what_is_behind_it_is_hidden() {
        const BEHIND: SurfaceId = 7;
        const DIALOG: SurfaceId = 8;
        let mut scene = scene_with_framed_game();
        scene.add(MENU);
        scene.set_popup(MENU, GAME, 13, 39);
        scene.get_mut(MENU).unwrap().content = content(100, 50);
        for id in [BEHIND, DIALOG] {
            scene.add(id);
            scene.set_toplevel(id);
            scene.get_mut(id).unwrap().content = content(400, 200);
        }
        scene.raise(GAME);
        scene.raise(DIALOG);
        assert_eq!(
            targets(&scene),
            [
                (VIEW, Rect::new(0, 0, 1920, 1080)),
                (MENU, Rect::new(20, 20, 200, 100)),
                (DIALOG, Rect::new(760, 440, 400, 200)),
            ]
        );
    }

    #[test]
    fn the_preview_of_a_launcher_and_a_tooltip_are_not_games() {
        let mut scene = scene_with_framed_game();
        scene.get_mut(VIEW).unwrap().content = content(400, 300);
        assert_eq!(targets(&scene)[0], (GAME, Rect::new(477, 254, 966, 572)));
        scene.get_mut(VIEW).unwrap().content = content(200, 40);
        scene.get_mut(GAME).unwrap().content = content(200, 40);
        assert_eq!(targets(&scene)[0], (GAME, Rect::new(860, 520, 200, 40)));
    }

    #[test]
    fn what_is_out_of_the_monitor_is_not_displayed() {
        let mut scene = scene_with_framed_game();
        scene.add(MENU);
        scene.set_popup(MENU, GAME, -300, 0);
        scene.get_mut(MENU).unwrap().content = content(100, 50);
        assert_eq!(targets(&scene), [(VIEW, Rect::new(0, 0, 1920, 1080))]);
    }

    #[test]
    fn a_point_of_the_enlarged_game_is_the_one_the_player_sees() {
        let mut scene = scene_with_framed_game();
        // The hidden window receives it, in its own coordinates.
        assert_eq!(under(&scene, 1000.0, 501.0), Some((GAME, (503.0, 279.5))));
        let area = scene.area(GAME).unwrap();
        assert_eq!(area.visible, Rect::new(0, 0, 1920, 1080));
        assert_eq!(area.to_monitor(503.0, 279.5), (1000.0, 501.0));
        let view = Rect::new(3, 29, 960, 540);
        assert_eq!(area.part(&view), area.visible);
        // Its frame is out of reach, even beside a narrower game.
        scene.get_mut(VIEW).unwrap().content = content(720, 540);
        scene.get_mut(GAME).unwrap().content = content(726, 572);
        assert_eq!(under(&scene, 238.0, 500.0), None);
        assert_eq!(under(&scene, 240.0, 500.0), Some((GAME, (3.0, 279.0))));
    }

    #[test]
    fn content_follows_scale_and_viewport() {
        let plain = Content::new((200, 100), 2, None, None).unwrap();
        assert_eq!((plain.width, plain.height), (100, 50));
        let source = Crop {
            x: 10.0,
            y: 0.0,
            width: 50.0,
            height: 50.0,
        };
        let cropped = Content::new((200, 100), 2, Some(source), Some((640, 480))).unwrap();
        assert_eq!((cropped.width, cropped.height), (640, 480));
        assert_eq!((cropped.crop.x, cropped.crop.width), (20.0, 100.0));
        let outside = Crop { x: 60.0, ..source };
        assert_eq!(Content::new((200, 100), 2, Some(outside), None), None);
        assert_eq!(Content::new((0, 100), 1, None, None), None);
    }

    #[test]
    fn a_window_is_centred_and_a_bigger_one_starts_at_the_corner() {
        let mut scene = scene_with_game(800, 600);
        assert_eq!(targets(&scene), [(GAME, Rect::new(560, 240, 800, 600))]);
        // Shadows around the window do not shift it.
        scene.get_mut(GAME).unwrap().window = Some(Rect::new(10, 10, 780, 580));
        assert_eq!(scene.layers()[0].target.x, 560);
        let game = scene.get_mut(GAME).unwrap();
        game.window = None;
        game.content = content(1920, 1200);
        assert_eq!(targets(&scene), [(GAME, Rect::new(0, 0, 1920, 1200))]);
    }

    #[test]
    fn subsurfaces_follow_their_parent_in_the_requested_order() {
        let mut scene = scene_with_game(1920, 1080);
        for id in [VIEW, MENU] {
            scene.add(id);
            assert!(scene.set_subsurface(id, GAME));
            scene.get_mut(id).unwrap().content = content(100, 100);
        }
        scene.move_subsurface(VIEW, 5, 7);
        let order = |scene: &Scene| scene.layers().iter().map(|l| l.surface).collect::<Vec<_>>();
        assert_eq!(order(&scene), [GAME, VIEW, MENU]);
        assert_eq!(scene.layers()[1].target, Rect::new(5, 7, 100, 100));
        assert!(scene.restack(MENU, VIEW, false));
        assert_eq!(order(&scene), [GAME, MENU, VIEW]);
        assert!(scene.restack(VIEW, GAME, false));
        assert_eq!(order(&scene), [VIEW, GAME, MENU]);
        assert!(scene.restack(MENU, VIEW, false));
        assert_eq!(order(&scene), [MENU, VIEW, GAME]);
        assert!(scene.restack(MENU, GAME, true));
        assert_eq!(order(&scene), [VIEW, GAME, MENU]);
        assert!(!scene.restack(MENU, MENU, true));
        assert!(!scene.restack(MENU, 99, true));
        scene.remove(VIEW);
        assert_eq!(order(&scene), [GAME, MENU]);
    }

    #[test]
    fn a_surface_cannot_become_its_own_ancestor() {
        let mut scene = scene_with_game(10, 10);
        scene.add(VIEW);
        assert!(scene.set_subsurface(VIEW, GAME));
        assert!(!scene.set_subsurface(GAME, VIEW));
        assert!(!scene.set_subsurface(VIEW, VIEW));
        assert!(!scene.set_subsurface(VIEW, 99));
        assert_eq!(scene.layers().len(), 1);
    }

    #[test]
    fn popups_are_placed_on_their_window_and_rise_with_it() {
        let mut scene = scene_with_game(800, 600);
        scene.add(MENU);
        scene.set_popup(MENU, GAME, 20, 30);
        scene.get_mut(MENU).unwrap().content = content(50, 50);
        scene.add(VIEW);
        scene.set_toplevel(VIEW);
        scene.get_mut(VIEW).unwrap().content = content(400, 400);
        assert_eq!(scene.active(), Some(VIEW));
        scene.raise(GAME);
        assert_eq!(scene.active(), Some(GAME));
        assert_eq!(
            targets(&scene)[1..],
            [
                (GAME, Rect::new(560, 240, 800, 600)),
                (MENU, Rect::new(580, 270, 50, 50))
            ]
        );
    }

    #[test]
    fn windows_without_content_neither_show_nor_receive_input() {
        let mut scene = scene_with_game(1920, 1080);
        scene.get_mut(GAME).unwrap().content = None;
        assert!(scene.layers().is_empty());
        assert_eq!(scene.active(), None);
        assert_eq!(scene.surface_at(5.0, 5.0), None);
    }

    #[test]
    fn input_goes_to_the_topmost_surface_accepting_it() {
        let mut scene = scene_with_game(1920, 1080);
        scene.add(VIEW);
        scene.set_subsurface(VIEW, GAME);
        scene.move_subsurface(VIEW, 100, 100);
        scene.get_mut(VIEW).unwrap().content = content(200, 200);
        assert_eq!(under(&scene, 150.0, 160.5), Some((VIEW, (50.0, 60.5))));
        // Wine lets the input of its rendering surfaces reach the window.
        scene.get_mut(VIEW).unwrap().input = Some(Vec::new());
        assert_eq!(under(&scene, 150.0, 160.5), Some((GAME, (150.0, 160.5))));
        assert_eq!(scene.surface_at(1920.0, 0.0), None);
    }

    #[test]
    fn the_cursor_is_above_everything_and_receives_nothing() {
        const CURSOR: SurfaceId = 9;
        let mut scene = scene_with_game(1920, 1080);
        scene.add(CURSOR);
        scene.get_mut(CURSOR).unwrap().content = content(32, 32);
        scene.move_pointer(100.7, 50.0);
        scene.set_cursor(Some((CURSOR, (4, 5))));
        let expected = (CURSOR, Rect::new(96, 45, 32, 32));
        assert_eq!(targets(&scene).last(), Some(&expected));
        let (under, ..) = scene.surface_at(100.7, 50.0).unwrap();
        assert_ne!(under, CURSOR);
        scene.remove(CURSOR);
        assert!(!scene.has_cursor());
    }

    #[test]
    fn the_monitor_is_fitted_without_distortion() {
        let fit = Fit::new((1920, 1080), (2688, 1216));
        let full = fit.to_display(Rect::new(0, 0, 1920, 1080));
        assert_eq!((full.y, full.height), (0, 1216));
        assert_eq!((full.x, full.width), (263, 2162));
        let left = fit.to_display(Rect::new(0, 0, 961, 1080));
        let right = fit.to_display(Rect::new(961, 0, 959, 1080));
        assert_eq!(left.x + left.width, right.x);
        assert_eq!(fit.to_monitor(100.0, 600.0, (1920, 1080)), None);
        let (x, y) = fit.to_monitor(1344.0, 608.0, (1920, 1080)).unwrap();
        assert!((x - 960.0).abs() < 1e-9 && (y - 540.0).abs() < 1e-9);
    }
}
