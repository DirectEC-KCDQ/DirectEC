// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Finds what changed between two pictures. SurfaceFlinger keeps the rest.

use directec_compositor::scene::{Crop, Fit, Layer, Rect, SurfaceId};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    Show(SurfaceId),
    Hide(SurfaceId),
    /// Position in the stack, from the bottom.
    Order(SurfaceId, i32),
    Geometry {
        surface: SurfaceId,
        /// In the pixels of the image.
        source: Rect,
        /// In the pixels of the phone.
        target: Rect,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Placement {
    order: i32,
    source: Rect,
    target: Rect,
}

/// What SurfaceFlinger was last told.
#[derive(Debug)]
pub struct Placements {
    fit: Fit,
    known: HashMap<SurfaceId, Placement>,
    visible: Vec<SurfaceId>,
}

impl Placements {
    pub fn new(fit: Fit) -> Self {
        Self {
            fit,
            known: HashMap::new(),
            visible: Vec::new(),
        }
    }

    /// The size of the display changed: every geometry is to be sent again.
    pub fn refit(&mut self, fit: Fit) {
        self.fit = fit;
        self.known.clear();
    }

    pub fn forget(&mut self, surface: SurfaceId) {
        self.known.remove(&surface);
        self.visible.retain(|&id| id != surface);
    }

    /// Changes leading to `layers`, given from bottom to top.
    pub fn update(&mut self, layers: &[Layer]) -> Vec<Change> {
        let mut changes = Vec::new();
        let is_shown = |id| layers.iter().any(|layer| layer.surface == id);
        for &surface in self.visible.iter().filter(|&&id| !is_shown(id)) {
            changes.push(Change::Hide(surface));
        }
        for (order, layer) in (0..).zip(layers) {
            let surface = layer.surface;
            let new = Placement {
                order,
                source: whole_pixels(layer.crop),
                target: at_least_one_pixel(self.fit.to_display(layer.target)),
            };
            let old = self.known.insert(surface, new);
            if old.is_none_or(|old| (old.source, old.target) != (new.source, new.target)) {
                changes.push(Change::Geometry {
                    surface,
                    source: new.source,
                    target: new.target,
                });
            }
            if old.is_none_or(|old| old.order != order) {
                changes.push(Change::Order(surface, order));
            }
            if !self.visible.contains(&surface) {
                changes.push(Change::Show(surface));
            }
        }
        self.visible = layers.iter().map(|layer| layer.surface).collect();
        changes
    }
}

/// SurfaceFlinger only crops at whole pixels, and refuses empty rectangles.
fn whole_pixels(crop: Crop) -> Rect {
    let (left, top) = (crop.x.round() as i32, crop.y.round() as i32);
    let right = (crop.x + crop.width).round() as i32;
    let bottom = (crop.y + crop.height).round() as i32;
    at_least_one_pixel(Rect::new(left, top, right - left, bottom - top))
}

fn at_least_one_pixel(rect: Rect) -> Rect {
    Rect::new(rect.x, rect.y, rect.width.max(1), rect.height.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(surface: SurfaceId, target: Rect) -> Layer {
        Layer {
            surface,
            crop: Crop {
                x: 0.0,
                y: 0.0,
                width: f64::from(target.width),
                height: f64::from(target.height),
            },
            target,
        }
    }

    fn placements() -> Placements {
        // A 16:9 monitor on a wider phone.
        Placements::new(Fit::new((1920, 1080), (2688, 1216)))
    }

    #[test]
    fn a_new_window_is_placed_then_shown() {
        let mut placements = placements();
        let game = layer(1, Rect::new(0, 0, 1920, 1080));
        assert_eq!(
            placements.update(&[game]),
            [
                Change::Geometry {
                    surface: 1,
                    source: Rect::new(0, 0, 1920, 1080),
                    target: Rect::new(263, 0, 2162, 1216),
                },
                Change::Order(1, 0),
                Change::Show(1),
            ]
        );
        assert!(placements.update(&[game]).is_empty());
    }

    #[test]
    fn only_what_moved_is_sent() {
        let mut placements = placements();
        let (a, b) = (
            layer(1, Rect::new(0, 0, 1920, 1080)),
            layer(2, Rect::new(10, 10, 100, 100)),
        );
        placements.update(&[a, b]);
        assert_eq!(
            placements.update(&[b, a]),
            [Change::Order(2, 0), Change::Order(1, 1)]
        );
        assert_eq!(
            placements.update(&[a]),
            [Change::Hide(2), Change::Order(1, 0)]
        );
        // Its place is remembered while it is hidden.
        assert_eq!(
            placements.update(&[a, b]),
            [Change::Order(2, 1), Change::Show(2)]
        );
    }

    #[test]
    fn a_forgotten_surface_starts_again_from_nothing() {
        let mut placements = placements();
        let window = layer(1, Rect::new(0, 0, 10, 10));
        placements.update(&[window]);
        placements.forget(1);
        assert!(placements.update(&[]).is_empty());
        assert_eq!(placements.update(&[window]).len(), 3);
    }

    #[test]
    fn a_new_display_size_places_everything_again() {
        let mut placements = placements();
        let window = layer(1, Rect::new(0, 0, 1920, 1080));
        placements.update(&[window]);
        placements.refit(Fit::new((1920, 1080), (1920, 1080)));
        let changes = placements.update(&[window]);
        assert!(matches!(
            changes[0],
            Change::Geometry { target, .. } if target == Rect::new(0, 0, 1920, 1080)
        ));
        assert!(!changes.contains(&Change::Show(1)));
    }

    #[test]
    fn rectangles_are_never_empty() {
        let crop = Crop {
            x: 3.2,
            y: 3.2,
            width: 0.1,
            height: 0.1,
        };
        assert_eq!(whole_pixels(crop), Rect::new(3, 3, 1, 1));
        let mut placements = Placements::new(Fit::new((1000, 1000), (10, 10)));
        let changes = placements.update(&[layer(1, Rect::new(0, 0, 1, 1))]);
        assert!(matches!(
            changes[0],
            Change::Geometry { target, .. } if (target.width, target.height) == (1, 1)
        ));
    }
}
