// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::parameters::{Value, Values};

const IS_HDR: u32 = 1;
const MOTION_IS_SMALL: u32 = 1 << 1;
const MOTION_IS_SHAKEN: u32 = 1 << 2;
const DEPTH_IS_INVERTED: u32 = 1 << 3;
const EXPOSES_ITSELF: u32 = 1 << 6;

const SHARES: [f32; 6] = [0.5, 0.58, 0.667, 1.0 / 3.0, 0.77, 1.0];
const LEAST_SHARE: f32 = 0.5;

pub fn drawn_size(quality: u32, width: u32, height: u32) -> Option<(u32, u32)> {
    let share = *SHARES.get(quality as usize)?;
    let part = |length: u32| ((length as f32 * share + 0.5) as u32).clamp(1, length.max(1));
    Some((part(width), part(height)))
}

pub fn advise(values: &mut Values) -> bool {
    let (width, height) = (values.whole("Width"), values.whole("Height"));
    let quality = values.whole("PerfQualityValue");
    let Some((best_width, best_height)) = drawn_size(quality, width, height) else {
        for name in ["OutWidth", "OutHeight"] {
            values.set(name, Value::Whole(0));
        }
        return true;
    };
    if width == 0 || height == 0 {
        return false;
    }
    let least = |length: u32| (length as f32 * LEAST_SHARE) as u64;
    for (name, value) in [
        ("OutWidth", u64::from(best_width)),
        ("OutHeight", u64::from(best_height)),
        ("DLSS.Get.Dynamic.Max.Render.Width", u64::from(width)),
        ("DLSS.Get.Dynamic.Max.Render.Height", u64::from(height)),
        ("DLSS.Get.Dynamic.Min.Render.Width", least(width)),
        ("DLSS.Get.Dynamic.Min.Render.Height", least(height)),
    ] {
        values.set(name, Value::Whole(value));
    }
    values.set("Sharpness", Value::Real(0.0));
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub drawn: (u32, u32),
    pub shown: (u32, u32),
    flags: u32,
}

impl Shape {
    pub fn from(values: &Values) -> Option<Self> {
        let size = |width, height| (values.whole(width), values.whole(height));
        let shape = Self {
            drawn: size("Width", "Height"),
            shown: size("OutWidth", "OutHeight"),
            flags: values.whole("DLSS.Feature.Create.Flags"),
        };
        let is_size =
            |(width, height)| (1..=16384).contains(&width) && (1..=16384).contains(&height);
        (is_size(shape.drawn) && is_size(shape.shown)).then_some(shape)
    }

    pub fn is_hdr(&self) -> bool {
        self.flags & IS_HDR != 0
    }

    pub fn has_small_motion(&self) -> bool {
        self.flags & MOTION_IS_SMALL != 0
    }

    pub fn has_shaken_motion(&self) -> bool {
        self.flags & MOTION_IS_SHAKEN != 0
    }

    pub fn has_inverted_depth(&self) -> bool {
        self.flags & DEPTH_IS_INVERTED != 0
    }

    pub fn exposes_itself(&self) -> bool {
        self.flags & EXPOSES_ITSELF != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub drawn: (u32, u32),
    pub jitter: (f32, f32),
    pub motion_scale: (f32, f32),
    pub exposure: f32,
    pub is_reset: bool,
    pub color_base: (u32, u32),
    pub depth_base: (u32, u32),
    pub motion_base: (u32, u32),
    pub output_base: (u32, u32),
}

impl Frame {
    pub fn from(values: &Values, shape: &Shape) -> Self {
        let pair = |x, y| (values.whole(x), values.whole(y));
        let scale = |name| {
            values
                .real(name)
                .filter(|&scale| scale != 0.0)
                .unwrap_or(1.0)
        };
        let positive = |name| {
            values
                .real(name)
                .filter(|&value| value > 0.0)
                .unwrap_or(1.0)
        };
        let drawn = match pair(
            "DLSS.Render.Subrect.Dimensions.Width",
            "DLSS.Render.Subrect.Dimensions.Height",
        ) {
            (0, _) | (_, 0) => shape.drawn,
            size => size,
        };
        Self {
            drawn,
            jitter: (
                values.real("Jitter.Offset.X").unwrap_or(0.0),
                values.real("Jitter.Offset.Y").unwrap_or(0.0),
            ),
            motion_scale: (scale("MV.Scale.X"), scale("MV.Scale.Y")),
            exposure: positive("DLSS.Pre.Exposure") / positive("DLSS.Exposure.Scale"),
            is_reset: values.whole("Reset") != 0,
            color_base: pair(
                "DLSS.Input.Color.Subrect.Base.X",
                "DLSS.Input.Color.Subrect.Base.Y",
            ),
            depth_base: pair(
                "DLSS.Input.Depth.Subrect.Base.X",
                "DLSS.Input.Depth.Subrect.Base.Y",
            ),
            motion_base: pair(
                "DLSS.Input.MV.Subrect.Base.X",
                "DLSS.Input.MV.Subrect.Base.Y",
            ),
            output_base: pair("DLSS.Output.Subrect.Base.X", "DLSS.Output.Subrect.Base.Y"),
        }
    }

    pub fn constants(&self, shape: &Shape, before: (f32, f32), has_exposure: bool) -> [u32; 32] {
        const INVERTED: u32 = 1;
        const EXPOSED: u32 = 1 << 1;
        const RESET: u32 = 1 << 2;
        let (width, height) = (self.drawn.0 as f32, self.drawn.1 as f32);
        let (field, density) = if shape.has_small_motion() {
            ((width, height), (1.0, 1.0))
        } else {
            let (wide, high) = (shape.shown.0 as f32, shape.shown.1 as f32);
            ((wide, high), (wide / width, high / height))
        };
        let shaken = if shape.has_shaken_motion() {
            let gap = |now: f32, before: f32, length: f32| (now - before) / length;
            (
                gap(self.jitter.0, before.0, width),
                gap(self.jitter.1, before.1, height),
            )
        } else {
            (0.0, 0.0)
        };
        let flag = |is_on: bool, bit| if is_on { bit } else { 0 };
        let mut all = [0; 32];
        let mut put = |at: usize, (x, y): (u32, u32)| (all[at], all[at + 1]) = (x, y);
        let bits = |(x, y): (f32, f32)| (x.to_bits(), y.to_bits());
        put(0, self.drawn);
        put(2, shape.shown);
        put(4, bits(self.jitter));
        put(
            6,
            bits((self.motion_scale.0 / field.0, self.motion_scale.1 / field.1)),
        );
        put(8, bits(shaken));
        put(10, self.color_base);
        put(12, self.depth_base);
        put(14, self.motion_base);
        put(16, self.output_base);
        put(18, bits(density));
        put(20, bits((self.exposure, 0.3)));
        all[22] = flag(shape.has_inverted_depth(), INVERTED)
            | flag(has_exposure, EXPOSED)
            | flag(self.is_reset, RESET);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(values: &mut Values, all: &[(&str, u64)]) {
        for &(name, value) in all {
            values.set(name, Value::Whole(value));
        }
    }

    #[test]
    fn a_game_is_told_in_which_size_to_draw() {
        let mut values = Values::default();
        whole(
            &mut values,
            &[("Width", 1920), ("Height", 1080), ("PerfQualityValue", 2)],
        );
        assert!(advise(&mut values));
        assert_eq!(values.whole("OutWidth"), 1281);
        assert_eq!(values.whole("OutHeight"), 720);
        assert_eq!(values.whole("DLSS.Get.Dynamic.Min.Render.Width"), 960);
        assert_eq!(values.whole("DLSS.Get.Dynamic.Max.Render.Height"), 1080);
        assert_eq!(drawn_size(5, 1280, 720), Some((1280, 720)));
        assert_eq!(drawn_size(3, 1280, 720), Some((427, 240)));
        whole(&mut values, &[("PerfQualityValue", 9)]);
        assert!(advise(&mut values));
        assert_eq!(values.whole("OutWidth"), 0);
    }

    #[test]
    fn what_makes_no_image_is_refused() {
        let mut values = Values::default();
        assert_eq!(Shape::from(&values), None);
        whole(
            &mut values,
            &[("Width", 640), ("Height", 360), ("OutWidth", 1280)],
        );
        assert_eq!(Shape::from(&values), None);
        whole(&mut values, &[("OutHeight", 720)]);
        assert_eq!(Shape::from(&values).unwrap().shown, (1280, 720));
    }

    #[test]
    fn the_motion_is_told_in_shares_of_the_image() {
        let mut values = Values::default();
        whole(
            &mut values,
            &[
                ("Width", 640),
                ("Height", 360),
                ("OutWidth", 1280),
                ("OutHeight", 720),
                ("DLSS.Feature.Create.Flags", 0b1010),
            ],
        );
        values.set("MV.Scale.X", Value::Real(640.0));
        values.set("MV.Scale.Y", Value::Real(-360.0));
        let shape = Shape::from(&values).unwrap();
        let frame = Frame::from(&values, &shape);
        assert_eq!(frame.drawn, (640, 360));
        let real = |all: &[u32; 32], at: usize| f32::from_bits(all[at]);
        let small = frame.constants(&shape, (0.0, 0.0), false);
        assert_eq!((real(&small, 6), real(&small, 7)), (1.0, -1.0));
        assert_eq!((real(&small, 18), small[22]), (1.0, 1));
        whole(&mut values, &[("DLSS.Feature.Create.Flags", 0)]);
        let shape = Shape::from(&values).unwrap();
        let large = frame.constants(&shape, (0.0, 0.0), true);
        assert_eq!((real(&large, 6), real(&large, 18)), (0.5, 2.0));
        assert_eq!(large[22], 2);
    }

    #[test]
    fn a_game_may_draw_less_from_one_image_to_the_next() {
        let mut values = Values::default();
        whole(
            &mut values,
            &[
                ("Width", 1280),
                ("Height", 720),
                ("OutWidth", 1920),
                ("OutHeight", 1080),
                ("DLSS.Render.Subrect.Dimensions.Width", 960),
                ("DLSS.Render.Subrect.Dimensions.Height", 540),
            ],
        );
        let shape = Shape::from(&values).unwrap();
        assert_eq!(Frame::from(&values, &shape).drawn, (960, 540));
    }

    #[test]
    fn a_motion_with_the_jitter_loses_it() {
        let mut values = Values::default();
        whole(
            &mut values,
            &[
                ("Width", 100),
                ("Height", 100),
                ("OutWidth", 200),
                ("OutHeight", 200),
                ("DLSS.Feature.Create.Flags", 0b110),
            ],
        );
        values.set("Jitter.Offset.X", Value::Real(0.5));
        let shape = Shape::from(&values).unwrap();
        let all = Frame::from(&values, &shape).constants(&shape, (-0.5, 0.0), false);
        assert_eq!(f32::from_bits(all[8]), 0.01);
    }
}
