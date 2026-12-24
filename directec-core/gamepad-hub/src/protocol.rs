// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

pub const SOCKET: &str = "gamepads";
pub const SLOTS: usize = 8;
const NAME: usize = 64;
const PAD: usize = 24;
pub const MAX_MESSAGE: usize = 2 + PAD + NAME;

pub mod button {
    pub const A: u32 = 0;
    pub const B: u32 = 1;
    pub const X: u32 = 2;
    pub const Y: u32 = 3;
    pub const BACK: u32 = 4;
    pub const GUIDE: u32 = 5;
    pub const START: u32 = 6;
    pub const LEFT_STICK: u32 = 7;
    pub const RIGHT_STICK: u32 = 8;
    pub const LEFT_SHOULDER: u32 = 9;
    pub const RIGHT_SHOULDER: u32 = 10;
    pub const UP: u32 = 11;
    pub const DOWN: u32 = 12;
    pub const LEFT: u32 = 13;
    pub const RIGHT: u32 = 14;
    pub const COUNT: u32 = 15;
}

pub mod axis {
    pub const LEFT_X: usize = 0;
    pub const LEFT_Y: usize = 1;
    pub const RIGHT_X: usize = 2;
    pub const RIGHT_Y: usize = 3;
    pub const LEFT_TRIGGER: usize = 4;
    pub const RIGHT_TRIGGER: usize = 5;
    pub const COUNT: usize = 6;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pad {
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
    pub buttons: u32,
    pub axes: [i16; axis::COUNT],
    pub name: String,
}

const TREMBLE: u16 = 64;

impl Pad {
    pub fn only_trembles(&self, sent: &Pad) -> bool {
        let is_still = |(&now, &before): (&i16, &i16)| {
            let is_mark = now == 0 || now == i16::MAX || now <= -i16::MAX;
            now == before || (!is_mark && now.abs_diff(before) <= TREMBLE)
        };
        self.axes.iter().zip(&sent.axes).all(is_still)
            && self.buttons == sent.buttons
            && (self.vendor, self.product, self.version)
                == (sent.vendor, sent.product, sent.version)
            && self.name == sent.name
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub slot: u8,
    pub pad: Option<Pad>,
}

impl Update {
    pub fn encode(&self) -> Vec<u8> {
        let mut message = vec![self.slot, u8::from(self.pad.is_some())];
        let Some(pad) = &self.pad else {
            return message;
        };
        for id in [pad.vendor, pad.product, pad.version, 0] {
            message.extend(id.to_le_bytes());
        }
        message.extend(pad.buttons.to_le_bytes());
        for value in pad.axes {
            message.extend(value.to_le_bytes());
        }
        let mut length = pad.name.len().min(NAME);
        while !pad.name.is_char_boundary(length) {
            length -= 1;
        }
        message.extend(&pad.name.as_bytes()[..length]);
        message
    }

    pub fn decode(message: &[u8]) -> Option<Self> {
        let (&[slot, is_connected], rest) = message.split_first_chunk::<2>()?;
        if usize::from(slot) >= SLOTS {
            return None;
        }
        if is_connected == 0 {
            return Some(Self { slot, pad: None });
        }
        let (fixed, name) = rest.split_first_chunk::<PAD>()?;
        let word = |index: usize| u16::from_le_bytes([fixed[index], fixed[index + 1]]);
        let mut axes = [0; axis::COUNT];
        for (index, value) in axes.iter_mut().enumerate() {
            *value = word(12 + 2 * index) as i16;
        }
        Some(Self {
            slot,
            pad: Some(Pad {
                vendor: word(0),
                product: word(2),
                version: word(4),
                buttons: u32::from(word(8)) | u32::from(word(10)) << 16,
                axes,
                name: String::from_utf8_lossy(name).into_owned(),
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rumble {
    pub slot: u8,
    pub low: u16,
    pub high: u16,
    pub milliseconds: u32,
}

impl Rumble {
    pub fn encode(&self) -> [u8; 9] {
        let mut message = [self.slot, 0, 0, 0, 0, 0, 0, 0, 0];
        message[1..3].copy_from_slice(&self.low.to_le_bytes());
        message[3..5].copy_from_slice(&self.high.to_le_bytes());
        message[5..9].copy_from_slice(&self.milliseconds.to_le_bytes());
        message
    }

    pub fn decode(message: &[u8]) -> Option<Self> {
        let &[slot, a, b, c, d, e, f, g, h] = message else {
            return None;
        };
        (usize::from(slot) < SLOTS).then_some(Self {
            slot,
            low: u16::from_le_bytes([a, b]),
            high: u16::from_le_bytes([c, d]),
            milliseconds: u32::from_le_bytes([e, f, g, h]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_the_journey() {
        let mut pad = Pad {
            vendor: 0x045e,
            product: 0x028e,
            version: 0x0114,
            buttons: 1 << button::A | 1 << button::RIGHT,
            axes: [i16::MIN, -1, 0, 1, 2, i16::MAX],
            name: "Manette à retour".into(),
        };
        let update = |pad: &Pad| Update {
            slot: 3,
            pad: Some(pad.clone()),
        };
        assert_eq!(Update::decode(&update(&pad).encode()), Some(update(&pad)));
        pad.name = "é".repeat(40);
        let message = update(&pad).encode();
        assert_eq!(message.len(), MAX_MESSAGE);
        let decoded = Update::decode(&message).unwrap().pad.unwrap();
        assert_eq!(decoded.name, "é".repeat(32));

        let gone = Update { slot: 7, pad: None };
        assert_eq!(Update::decode(&gone.encode()), Some(gone));
        let rumble = Rumble {
            slot: 1,
            low: 0xffff,
            high: 0x1234,
            milliseconds: 100_000,
        };
        assert_eq!(Rumble::decode(&rumble.encode()), Some(rumble));
    }

    #[test]
    fn a_stick_at_rest_is_quiet_and_a_move_is_not_lost() {
        let pad = |x: i16| Pad {
            axes: [x, 2752, -672, -208, 0, 0],
            ..Pad::default()
        };
        assert!(pad(2032).only_trembles(&pad(2016)));
        assert!(pad(2016).only_trembles(&pad(2016)));
        assert!(!pad(2090).only_trembles(&pad(2016)));
        let mut sent = pad(2016);
        let moves = (2016..4016).filter(|&x| {
            let is_told = !pad(x).only_trembles(&sent);
            if is_told {
                sent = pad(x);
            }
            is_told
        });
        assert_eq!(moves.count(), 30);
        for (now, before) in [
            (0, 40),
            (i16::MAX, 32_730),
            (i16::MIN, -32_760),
            (-32_767, -32_740),
        ] {
            assert!(!pad(now).only_trembles(&pad(before)), "{now}");
        }
        let pressed = Pad {
            buttons: 1,
            ..pad(2016)
        };
        assert!(!pressed.only_trembles(&pad(2016)));
    }

    #[test]
    fn malformed_messages_are_refused() {
        for message in [&[][..], &[0], &[8, 0], &[0, 1, 2, 3], &[0, 1].repeat(12)] {
            assert_eq!(Update::decode(message), None, "{message:?}");
        }
        assert_eq!(Rumble::decode(&[0; 8]), None);
        assert_eq!(Rumble::decode(&[9, 0, 0, 0, 0, 0, 0, 0, 0]), None);
    }
}
