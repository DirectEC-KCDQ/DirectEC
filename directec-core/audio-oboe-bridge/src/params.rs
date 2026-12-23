// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Negotiation of the stream parameters. The structures live in memory
//! allocated by Wine from the sizes we report.

use crate::errno::EINVAL;

/// Sample formats AAudio plays without conversion on our side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    S16,
    S24Packed,
    S32,
    Float,
}

impl Format {
    pub const ALL: [Self; 4] = [Self::S16, Self::S24Packed, Self::S32, Self::Float];

    /// `snd_pcm_format_t`
    pub fn alsa(self) -> i32 {
        match self {
            Self::S16 => 2,
            Self::S32 => 10,
            Self::Float => 14,
            Self::S24Packed => 32,
        }
    }

    pub fn from_alsa(format: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.alsa() == format)
    }

    /// `aaudio_format_t`
    pub fn aaudio(self) -> i32 {
        match self {
            Self::S16 => 1,
            Self::Float => 2,
            Self::S24Packed => 3,
            Self::S32 => 4,
        }
    }

    pub fn bytes(self) -> usize {
        match self {
            Self::S16 => 2,
            Self::S24Packed => 3,
            Self::S32 | Self::Float => 4,
        }
    }
}

/// Bytes per sample and value of silence for any format Wine may ask about.
pub fn silence(alsa_format: i32) -> Option<(usize, u8)> {
    match alsa_format {
        0 => Some((1, 0)),
        1 => Some((1, 0x80)),
        2 => Some((2, 0)),
        6 | 10 | 14 => Some((4, 0)),
        16 => Some((8, 0)),
        32 => Some((3, 0)),
        _ => None,
    }
}

pub const MIN_RATE: u32 = 8_000;
pub const MAX_RATE: u32 = 192_000;
/// Phones render two channels. Announcing more would let games send centre and
/// surround channels that nobody hears.
pub const MAX_CHANNELS: u32 = 2;
const PERIOD_US: std::ops::RangeInclusive<u32> = 1_000..=100_000;
const PERIODS: std::ops::RangeInclusive<u32> = 2..=64;

/// Final parameters of a stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub format: Format,
    pub channels: u32,
    pub rate: u32,
    pub period_frames: u64,
    pub buffer_frames: u64,
}

impl Config {
    pub fn frame_bytes(&self) -> usize {
        self.format.bytes() * self.channels as usize
    }
}

/// Our `snd_pcm_hw_params_t`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct HwParams {
    format: i32,
    channels: u32,
    rate: u32,
    period_us: u32,
    periods: u32,
    /// Zero until set explicitly: derived from the periods.
    buffer_frames: u64,
}

impl Default for HwParams {
    fn default() -> Self {
        Self {
            format: Format::Float.alsa(),
            channels: MAX_CHANNELS,
            rate: 48_000,
            period_us: 10_000,
            periods: 4,
            buffer_frames: 0,
        }
    }
}

impl HwParams {
    pub fn set_format(&mut self, format: i32) -> Result<(), i32> {
        self.format = Format::from_alsa(format).ok_or(EINVAL)?.alsa();
        Ok(())
    }

    pub fn set_channels(&mut self, channels: u32) -> Result<(), i32> {
        if !(1..=MAX_CHANNELS).contains(&channels) {
            return Err(EINVAL);
        }
        self.channels = channels;
        Ok(())
    }

    /// The `near` functions return the value actually retained.
    pub fn set_rate_near(&mut self, rate: u32) -> u32 {
        self.rate = rate.clamp(MIN_RATE, MAX_RATE);
        self.rate
    }

    pub fn set_period_time_near(&mut self, microseconds: u32) -> u32 {
        self.period_us = microseconds.clamp(*PERIOD_US.start(), *PERIOD_US.end());
        self.period_us
    }

    pub fn set_periods_near(&mut self, periods: u32) -> u32 {
        self.periods = periods.clamp(*PERIODS.start(), *PERIODS.end());
        self.buffer_frames = 0;
        self.periods
    }

    pub fn set_buffer_size_near(&mut self, frames: u64) -> u64 {
        // Two seconds are far beyond what any game asks for.
        let longest = u64::from(self.rate) * 2;
        self.buffer_frames = frames.clamp(self.period_frames() * 2, longest);
        self.buffer_frames
    }

    pub fn period_frames(&self) -> u64 {
        (u64::from(self.rate) * u64::from(self.period_us) / 1_000_000).max(1)
    }

    pub fn buffer_frames(&self) -> u64 {
        let period = self.period_frames();
        match self.buffer_frames {
            0 => period * u64::from(self.periods),
            // The rate or the period may have changed since.
            frames => frames.max(period * 2),
        }
    }

    pub fn config(&self) -> Result<Config, i32> {
        Ok(Config {
            format: Format::from_alsa(self.format).ok_or(EINVAL)?,
            channels: self.channels,
            rate: self.rate,
            period_frames: self.period_frames(),
            buffer_frames: self.buffer_frames(),
        })
    }
}

/// Our `snd_pcm_sw_params_t`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwParams {
    pub start_threshold: u64,
    pub stop_threshold: u64,
}

impl Default for SwParams {
    fn default() -> Self {
        Self {
            start_threshold: 1,
            stop_threshold: u64::MAX,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_what_wine_mixes_in() {
        let config = HwParams::default().config().unwrap();
        assert_eq!((config.format, config.rate), (Format::Float, 48_000));
        assert_eq!((config.period_frames, config.buffer_frames), (480, 1920));
        assert_eq!(config.frame_bytes(), 8);
    }

    #[test]
    fn unsupported_values_are_refused_and_change_nothing() {
        let mut params = HwParams::default();
        assert_eq!(params.set_format(1), Err(EINVAL));
        assert_eq!(params.set_channels(6), Err(EINVAL));
        assert_eq!(params.set_channels(0), Err(EINVAL));
        assert_eq!(params.config(), HwParams::default().config());
    }

    #[test]
    fn near_values_are_clamped_and_reported() {
        let mut params = HwParams::default();
        assert_eq!(params.set_rate_near(1_000_000), MAX_RATE);
        assert_eq!(params.set_rate_near(44_100), 44_100);
        assert_eq!(params.set_period_time_near(10), 1_000);
        assert_eq!(params.set_period_time_near(10_000), 10_000);
        assert_eq!(params.period_frames(), 441);
        assert_eq!(params.set_buffer_size_near(1), 882);
        assert_eq!(params.set_buffer_size_near(u64::MAX), 88_200);
        assert_eq!(params.set_periods_near(3), 3);
        assert_eq!(params.buffer_frames(), 1323);
    }

    #[test]
    fn a_buffer_always_holds_two_periods_whatever_the_order_of_calls() {
        let mut params = HwParams::default();
        params.set_buffer_size_near(960);
        params.set_period_time_near(100_000);
        assert_eq!(params.config().unwrap().buffer_frames, 9_600);
    }

    #[test]
    fn format_numbers_round_trip() {
        for format in Format::ALL {
            assert_eq!(Format::from_alsa(format.alsa()), Some(format));
            assert_eq!(silence(format.alsa()), Some((format.bytes(), 0)));
        }
        assert_eq!(silence(1), Some((1, 0x80)));
        assert_eq!(silence(-1), None);
    }
}
