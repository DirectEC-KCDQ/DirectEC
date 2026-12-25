// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Whole(u64),
    Signed(i64),
    Real(f64),
    Address(usize),
}

impl Value {
    pub fn real(self) -> f64 {
        match self {
            Self::Whole(value) => value as f64,
            Self::Signed(value) => value as f64,
            Self::Real(value) => value,
            Self::Address(_) => 0.0,
        }
    }

    pub fn whole(self) -> u64 {
        match self {
            Self::Whole(value) => value,
            Self::Signed(value) => value as u64,
            Self::Real(value) => value as i64 as u64,
            Self::Address(value) => value as u64,
        }
    }

    pub fn address(self) -> usize {
        match self {
            Self::Address(value) => value,
            Self::Whole(value) => value as usize,
            _ => 0,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct Values(Vec<(String, Value)>);

impl Values {
    pub fn set(&mut self, name: &str, value: Value) {
        match self.0.iter_mut().find(|(known, _)| known == name) {
            Some((_, old)) => *old = value,
            None => self.0.push((name.to_owned(), value)),
        }
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        let found = self.0.iter().find(|(known, _)| known == name);
        found.map(|(_, value)| *value)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn whole(&self, name: &str) -> u32 {
        self.get(name).map_or(0, |value| value.whole() as u32)
    }

    pub fn real(&self, name: &str) -> Option<f32> {
        self.get(name).map(|value| value.real() as f32)
    }

    pub fn address(&self, name: &str) -> usize {
        self.get(name).map_or(0, Value::address)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_read_as_any_other_kind() {
        let mut values = Values::default();
        values.set("Width", Value::Whole(1280));
        values.set("Jitter.Offset.X", Value::Real(-0.25));
        values.set("Reset", Value::Signed(1));
        assert_eq!(values.real("Width"), Some(1280.0));
        assert_eq!(values.real("Jitter.Offset.X"), Some(-0.25));
        assert_eq!(values.whole("Reset"), 1);
        assert_eq!(values.whole("Height"), 0);
        assert_eq!(values.real("Height"), None);
        values.set("Width", Value::Signed(960));
        assert_eq!(values.whole("Width"), 960);
        assert_eq!(values.address("Jitter.Offset.X"), 0);
        values.clear();
        assert_eq!(values.get("Width"), None);
    }
}
