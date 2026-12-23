// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! State machine of a PCM stream, independent of the audio system behind it.

use crate::errno::{EAGAIN, EBADFD, EINTR, EPIPE, ESTRPIPE};
use crate::params::{Config, SwParams};
use crate::ring::{ring, Consumer, Producer};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Playback,
    Capture,
}

/// `snd_pcm_state_t`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum State {
    Open = 0,
    Setup = 1,
    Prepared = 2,
    Running = 3,
}

/// Side of the ring used by the real-time callback.
pub enum End {
    Playback(Consumer),
    Capture(Producer),
}

/// An audio system. Errors are positive error numbers.
pub trait Engine: Sized {
    fn open(config: &Config, end: End) -> Result<Self, i32>;
    fn start(&mut self) -> Result<(), i32>;
    /// The device is gone; the stream will not call back any more.
    fn is_disconnected(&self) -> bool;
    /// Called regularly outside of the real-time thread.
    fn maintain(&mut self) {}
}

enum Side {
    Playback(Producer),
    Capture(Consumer),
}

struct Link<E> {
    // Declared first, hence dropped first: the callback stops before our side.
    engine: E,
    side: Side,
}

pub struct Pcm<E> {
    direction: Direction,
    state: State,
    config: Option<Config>,
    pub software: SwParams,
    link: Option<Link<E>>,
    last_attempt: Option<Instant>,
}

/// Reopening is tried at this pace while no device is available.
const RETRY: Duration = Duration::from_millis(500);

impl<E: Engine> Pcm<E> {
    pub fn new(direction: Direction) -> Self {
        Self {
            direction,
            state: State::Open,
            config: None,
            software: SwParams::default(),
            link: None,
            last_attempt: None,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// Zero until the stream is configured.
    pub fn frame_bytes(&self) -> usize {
        self.config.map_or(0, |config| config.frame_bytes())
    }

    fn connect(&self, config: &Config) -> Result<Link<E>, i32> {
        let (producer, consumer) = ring(config.buffer_frames, config.frame_bytes());
        let (end, side) = match self.direction {
            Direction::Playback => (End::Playback(consumer), Side::Playback(producer)),
            Direction::Capture => (End::Capture(producer), Side::Capture(consumer)),
        };
        Ok(Link {
            engine: E::open(config, end)?,
            side,
        })
    }

    /// Opens the device. Like ALSA, leaves the stream prepared.
    pub fn configure(&mut self, config: Config) -> Result<(), i32> {
        self.link = None;
        self.link = Some(self.connect(&config)?);
        self.config = Some(config);
        self.state = State::Prepared;
        Ok(())
    }

    fn require_prepared(&self) -> Result<Config, i32> {
        match (self.state, self.config) {
            (State::Prepared | State::Running, Some(config)) => Ok(config),
            _ => Err(EBADFD),
        }
    }

    pub fn prepare(&mut self) -> Result<(), i32> {
        if self.config.is_none() {
            return Err(EBADFD);
        }
        self.discard();
        self.state = State::Prepared;
        Ok(())
    }

    /// Stops at once. The device keeps running on silence: programs that drop a
    /// stream either close it or restart it immediately.
    pub fn drop_frames(&mut self) -> Result<(), i32> {
        if self.config.is_none() {
            return Err(EBADFD);
        }
        self.discard();
        self.state = State::Setup;
        Ok(())
    }

    pub fn discard(&mut self) {
        match self.link.as_mut().map(|link| &mut link.side) {
            Some(Side::Playback(producer)) => producer.discard(),
            Some(Side::Capture(consumer)) => consumer.clear(),
            None => {}
        }
    }

    /// Replaces a lost device. Without one, playback goes nowhere so that the
    /// game continues.
    fn maintain(&mut self, config: &Config) {
        if let Some(link) = &mut self.link {
            if !link.engine.is_disconnected() {
                link.engine.maintain();
                return;
            }
            self.link = None;
            self.last_attempt = None;
        }
        if self.last_attempt.is_some_and(|at| at.elapsed() < RETRY) {
            return;
        }
        self.last_attempt = Some(Instant::now());
        if let Ok(mut link) = self.connect(config) {
            if self.state != State::Running || link.engine.start().is_ok() {
                self.link = Some(link);
            }
        }
    }

    /// Frames that can be written, or read when recording.
    pub fn available(&mut self) -> Result<u64, i32> {
        let config = self.require_prepared()?;
        self.maintain(&config);
        Ok(match self.link.as_ref().map(|link| &link.side) {
            Some(Side::Playback(producer)) => producer.free(),
            Some(Side::Capture(consumer)) => consumer.queued(),
            None if self.direction == Direction::Playback => config.buffer_frames,
            None => 0,
        })
    }

    fn start(&mut self) -> Result<(), i32> {
        if let Some(link) = &mut self.link {
            link.engine.start()?;
        }
        self.state = State::Running;
        Ok(())
    }

    /// Writes whole frames, never waits.
    pub fn write(&mut self, source: &[u8]) -> Result<u64, i32> {
        let config = self.require_prepared()?;
        if self.direction != Direction::Playback {
            return Err(EBADFD);
        }
        self.maintain(&config);
        let requested = (source.len() / config.frame_bytes()) as u64;
        let (written, queued) = match &mut self.link {
            Some(Link {
                side: Side::Playback(producer),
                ..
            }) => (producer.write(source), producer.queued()),
            _ => (requested, requested),
        };
        let threshold = self.software.start_threshold.min(config.buffer_frames);
        if self.state == State::Prepared && queued > 0 && queued >= threshold {
            self.start()?;
        }
        if written == 0 && requested > 0 {
            return Err(EAGAIN);
        }
        Ok(written)
    }

    /// Reads whole frames, never waits. The first call starts recording.
    pub fn read(&mut self, target: &mut [u8]) -> Result<u64, i32> {
        let config = self.require_prepared()?;
        if self.direction != Direction::Capture {
            return Err(EBADFD);
        }
        self.maintain(&config);
        if self.state == State::Prepared {
            self.start()?;
        }
        let read = match &mut self.link {
            Some(Link {
                side: Side::Capture(consumer),
                ..
            }) => consumer.read(target),
            _ => 0,
        };
        if read == 0 && target.len() >= config.frame_bytes() {
            return Err(EAGAIN);
        }
        Ok(read)
    }

    /// `error` is negative, as received by `snd_pcm_recover`.
    pub fn recover(&mut self, error: i32) -> Result<(), i32> {
        match -error {
            EINTR => Ok(()),
            EPIPE | ESTRPIPE => self.prepare(),
            other => Err(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::errno::{EINVAL, ENODEV};
    use crate::params::HwParams;
    use std::cell::RefCell;

    #[derive(Default)]
    struct World {
        ends: Vec<Option<End>>,
        started: Vec<bool>,
        unplugged: Vec<bool>,
        no_device: bool,
    }

    thread_local!(static WORLD: RefCell<World> = RefCell::default());

    struct Fake(usize);

    impl Engine for Fake {
        fn open(_: &Config, end: End) -> Result<Self, i32> {
            WORLD.with_borrow_mut(|world| {
                if world.no_device {
                    return Err(ENODEV);
                }
                world.ends.push(Some(end));
                world.started.push(false);
                world.unplugged.push(false);
                Ok(Self(world.ends.len() - 1))
            })
        }

        fn start(&mut self) -> Result<(), i32> {
            WORLD.with_borrow_mut(|world| world.started[self.0] = true);
            Ok(())
        }

        fn is_disconnected(&self) -> bool {
            WORLD.with_borrow(|world| world.unplugged[self.0])
        }
    }

    /// Runs one callback of stream `index` and returns what it consumed.
    fn render(index: usize, bytes: usize) -> Vec<u8> {
        WORLD.with_borrow_mut(|world| {
            let mut out = vec![0; bytes];
            match world.ends[index].as_mut().unwrap() {
                End::Playback(consumer) => {
                    let frames = consumer.read(&mut out) as usize;
                    out.truncate(frames * 8);
                }
                End::Capture(producer) => {
                    producer.write(&vec![7; bytes]);
                }
            }
            out
        })
    }

    fn opened(direction: Direction) -> Pcm<Fake> {
        let mut pcm = Pcm::new(direction);
        pcm.configure(HwParams::default().config().unwrap())
            .unwrap();
        pcm
    }

    #[test]
    fn the_first_write_starts_playback() {
        let mut pcm = opened(Direction::Playback);
        assert_eq!(pcm.state(), State::Prepared);
        assert_eq!(pcm.available(), Ok(1920));
        assert_eq!(pcm.write(&[1; 80]), Ok(10));
        assert_eq!(pcm.state(), State::Running);
        assert!(WORLD.with_borrow(|world| world.started[0]));
        assert_eq!(render(0, 800), [1; 80]);
        // The underrun that follows does not stop the stream.
        assert!(render(0, 800).is_empty());
        assert_eq!(pcm.available(), Ok(1920));
        assert_eq!(pcm.state(), State::Running);
    }

    #[test]
    fn the_start_threshold_is_honoured() {
        let mut pcm = opened(Direction::Playback);
        pcm.software.start_threshold = 20;
        pcm.write(&[1; 80]).unwrap();
        assert_eq!(pcm.state(), State::Prepared);
        pcm.write(&[1; 80]).unwrap();
        assert_eq!(pcm.state(), State::Running);
    }

    #[test]
    fn a_full_buffer_asks_to_try_again() {
        let mut pcm = opened(Direction::Playback);
        assert_eq!(pcm.write(&vec![1; 2000 * 8]), Ok(1920));
        assert_eq!(pcm.write(&[1; 8]), Err(EAGAIN));
        assert_eq!(pcm.write(&[]), Ok(0));
    }

    #[test]
    fn dropped_frames_are_not_played_and_prepare_allows_a_restart() {
        let mut pcm = opened(Direction::Playback);
        pcm.write(&[1; 80]).unwrap();
        pcm.drop_frames().unwrap();
        assert_eq!(pcm.write(&[2; 8]), Err(EBADFD));
        pcm.prepare().unwrap();
        pcm.write(&[3; 8]).unwrap();
        assert_eq!(render(0, 800), [3; 8]);
    }

    #[test]
    fn unplugging_headphones_moves_the_stream_to_the_new_output() {
        let mut pcm = opened(Direction::Playback);
        pcm.write(&[1; 80]).unwrap();
        WORLD.with_borrow_mut(|world| world.unplugged[0] = true);
        assert_eq!(pcm.write(&[2; 80]), Ok(10));
        assert!(WORLD.with_borrow(|world| world.started[1]));
        assert_eq!(render(1, 800), [2; 80]);
    }

    #[test]
    fn a_game_keeps_running_without_any_output() {
        let mut pcm = opened(Direction::Playback);
        pcm.write(&[1; 80]).unwrap();
        WORLD.with_borrow_mut(|world| {
            world.unplugged[0] = true;
            world.no_device = true;
        });
        assert_eq!(pcm.available(), Ok(1920));
        assert_eq!(pcm.write(&[1; 80]), Ok(10));
        assert_eq!(pcm.state(), State::Running);
        // The device returns: picked up once the retry delay has passed.
        WORLD.with_borrow_mut(|world| world.no_device = false);
        pcm.last_attempt = Instant::now().checked_sub(RETRY);
        pcm.write(&[5; 8]).unwrap();
        assert_eq!(render(1, 800), [5; 8]);
    }

    #[test]
    fn opening_without_a_device_fails() {
        WORLD.with_borrow_mut(|world| world.no_device = true);
        let mut pcm = Pcm::<Fake>::new(Direction::Playback);
        let config = HwParams::default().config().unwrap();
        assert_eq!(pcm.configure(config), Err(ENODEV));
        assert_eq!(pcm.available(), Err(EBADFD));
    }

    #[test]
    fn the_first_read_starts_recording() {
        let mut pcm = opened(Direction::Capture);
        let mut target = [0; 80];
        assert_eq!(pcm.read(&mut target), Err(EAGAIN));
        assert_eq!(pcm.state(), State::Running);
        render(0, 40);
        assert_eq!(pcm.available(), Ok(5));
        assert_eq!(pcm.read(&mut target), Ok(5));
        assert_eq!(target[..40], [7; 40]);
        assert_eq!(pcm.write(&[0; 8]), Err(EBADFD));
    }

    #[test]
    fn recovery_only_covers_stream_errors() {
        let mut pcm = opened(Direction::Playback);
        assert_eq!(pcm.recover(-EPIPE), Ok(()));
        assert_eq!(pcm.recover(-EINTR), Ok(()));
        assert_eq!(pcm.recover(-EINVAL), Err(EINVAL));
    }
}
