// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::processors::{allow, allowed, speeds, Set, FOLDER};
use crate::threads::Role;
use crate::Power;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Copy, Debug)]
pub struct Load {
    pub thread: i32,
    pub share: u64,
    pub role: Option<Role>,
    pub processor: usize,
}

const LEAST_SHARE: u64 = 35;
const LEAST_KEPT: u64 = 20;
const HOLDER: u64 = 10;
const MAKER: u64 = 15;
const PATIENCE: usize = 3;
const FAST: u64 = 85;
const BIG: u64 = 50;
const MOST_SEATS: usize = 2;

pub trait Kernel {
    fn allowed(&self, thread: i32) -> Option<Set>;
    fn allow(&self, thread: i32, processors: Set) -> bool;
}

pub struct Linux;

impl Kernel for Linux {
    fn allowed(&self, thread: i32) -> Option<Set> {
        allowed(thread)
    }

    fn allow(&self, thread: i32, processors: Set) -> bool {
        allow(thread, processors)
    }
}

pub struct Places<K: Kernel> {
    kernel: K,
    order: Vec<usize>,
    fast: Set,
    seats: usize,
    wrong: usize,
    seated: Vec<i32>,
    given: HashMap<i32, Option<Set>>,
}

fn set(processors: &[usize]) -> Set {
    processors.iter().map(|&cpu| 1 << cpu).sum()
}

impl Places<Linux> {
    pub fn new(power: Power) -> Self {
        let speeds = match power {
            Power::Battery => Vec::new(),
            Power::Balanced | Power::Performance => speeds(Path::new(FOLDER)),
        };
        Self::with(Linux, &speeds)
    }
}

impl<K: Kernel> Places<K> {
    fn with(kernel: K, speeds: &[(usize, u64)]) -> Self {
        let usable = kernel.allowed(0).unwrap_or(0);
        let mut order: Vec<_> = (speeds.iter().copied())
            .filter(|&(cpu, _)| usable >> cpu & 1 == 1)
            .collect();
        order.sort_by_key(|&(cpu, speed)| (std::cmp::Reverse(speed), std::cmp::Reverse(cpu)));
        let best = order.first().map_or(0, |&(_, speed)| speed);
        let above = |percent: u64| -> Vec<usize> {
            (order.iter())
                .filter(|&&(_, speed)| speed * 100 >= best * percent)
                .map(|&(cpu, _)| cpu)
                .collect()
        };
        Self {
            kernel,
            fast: set(&above(FAST)),
            seats: (above(BIG).len() / 3).min(MOST_SEATS),
            order: order.into_iter().map(|(cpu, _)| cpu).collect(),
            wrong: 0,
            seated: Vec::new(),
            given: HashMap::new(),
        }
    }

    fn is_ours(&self, processors: Set) -> bool {
        (0..=self.seats).any(|seats| set(&self.order[seats..]) == processors)
            || (self.order[..self.seats].iter()).any(|&cpu| 1 << cpu == processors)
    }

    pub fn arrange(&mut self, loads: &[Load], is_late: bool) {
        if self.seats == 0 {
            return;
        }
        let chosen = choose(loads, self.seats, |thread| self.seated.contains(&thread));
        if self.seated.is_empty() {
            let is_slow = |load: &Load| self.fast >> load.processor & 1 == 0;
            let first = chosen.first();
            let is_wrong =
                is_late && (loads.iter()).any(|load| Some(&load.thread) == first && is_slow(load));
            self.wrong = if is_wrong { self.wrong + 1 } else { 0 };
            if self.wrong >= PATIENCE {
                self.seat(chosen, loads);
            } else if !self.given.is_empty() {
                self.share_out(loads);
                self.given.clear();
            }
        } else {
            self.seat(chosen, loads);
        }
    }

    fn seat(&mut self, chosen: Vec<i32>, loads: &[Load]) {
        self.wrong = 0;
        if chosen != self.seated {
            directec_flux::tell!(
                "seated",
                threads = directec_flux::Value::Raw(&format!("{chosen:?}"))
            );
        }
        self.seated = chosen;
        self.share_out(loads);
    }

    fn share_out(&mut self, loads: &[Load]) {
        let all = set(&self.order);
        let rest = set(&self.order[self.seated.len()..]);
        let is_new = self.given.is_empty();
        self.given
            .retain(|thread, _| loads.iter().any(|load| load.thread == *thread));
        for thread in loads.iter().map(|load| load.thread) {
            let rank = self.seated.iter().position(|&seated| seated == thread);
            let wish = rank.map_or(rest, |rank| 1 << self.order[rank]);
            let now = self.given.get(&thread).copied().unwrap_or_else(|| {
                let is_usual = |&now: &Set| now == all || (!is_new && self.is_ours(now));
                self.kernel.allowed(thread).filter(is_usual)
            });
            let is_done = now.is_some_and(|now| now != wish) && self.kernel.allow(thread, wish);
            (self.given).insert(thread, if is_done { Some(wish) } else { now });
        }
    }
}

impl<K: Kernel> Drop for Places<K> {
    fn drop(&mut self) {
        let all = set(&self.order);
        for (&thread, &given) in &self.given {
            if given.is_some_and(|given| given != all) {
                self.kernel.allow(thread, all);
            }
        }
    }
}

fn choose(loads: &[Load], most: usize, has_seat: impl Fn(i32) -> bool) -> Vec<i32> {
    let mut wanted: Vec<(u64, i32)> = (loads.iter())
        .filter(|load| matches!(load.role, None | Some(Role::Image)))
        .filter_map(|load| {
            let has_seat = has_seat(load.thread);
            let least = if has_seat { LEAST_KEPT } else { LEAST_SHARE };
            let bonus = u64::from(has_seat) * HOLDER + u64::from(load.role.is_some()) * MAKER;
            (load.share >= least).then_some((load.share + bonus, load.thread))
        })
        .collect();
    wanted.sort_unstable_by(|a, b| b.cmp(a));
    wanted.truncate(most);
    wanted.into_iter().map(|(_, thread)| thread).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn load(thread: i32, share: u64, role: Option<Role>) -> Load {
        Load {
            thread,
            share,
            role,
            processor: 0,
        }
    }

    struct Phone {
        speeds: Vec<(usize, u64)>,
        all: Set,
        now: RefCell<HashMap<i32, Set>>,
        orders: RefCell<usize>,
        refuses: bool,
    }

    impl Phone {
        fn new(speeds: &[u64]) -> Self {
            Self {
                speeds: speeds.iter().copied().enumerate().collect(),
                all: (1 << speeds.len()) - 1,
                now: RefCell::default(),
                orders: RefCell::default(),
                refuses: false,
            }
        }

        fn places(&self) -> Places<&Self> {
            Places::with(self, &self.speeds)
        }

        fn of(&self, thread: i32) -> Set {
            *self.now.borrow().get(&thread).unwrap_or(&self.all)
        }

        fn start(&self, thread: i32, processors: Set) {
            self.now.borrow_mut().insert(thread, processors);
        }

        fn orders(&self) -> usize {
            std::mem::take(&mut *self.orders.borrow_mut())
        }
    }

    impl Kernel for &Phone {
        fn allowed(&self, thread: i32) -> Option<Set> {
            Some(self.of(thread))
        }

        fn allow(&self, thread: i32, processors: Set) -> bool {
            *self.orders.borrow_mut() += 1;
            if !self.refuses {
                self.start(thread, processors);
            }
            !self.refuses
        }
    }

    const ELITE: &[u64] = &[762, 762, 762, 762, 762, 762, 1024, 1024];
    const SNAPDRAGON_870: &[u64] = &[253, 253, 253, 253, 777, 777, 777, 1024];
    const SNAPDRAGON_8_GEN_3: &[u64] = &[379, 379, 923, 923, 867, 867, 867, 1024];
    const EXYNOS_2100: &[u64] = &[290, 290, 290, 290, 830, 830, 830, 1024];
    const EXYNOS_2500: &[u64] = &[260, 260, 620, 620, 620, 620, 620, 760, 760, 1024];
    const DIMENSITY_8100: &[u64] = &[340, 340, 340, 340, 1024, 1024, 1024, 1024];
    const DIMENSITY_9300: &[u64] = &[520, 520, 520, 520, 900, 900, 900, 1024];
    const CHIPS: [&[u64]; 7] = [
        ELITE,
        SNAPDRAGON_870,
        SNAPDRAGON_8_GEN_3,
        EXYNOS_2100,
        EXYNOS_2500,
        DIMENSITY_8100,
        DIMENSITY_9300,
    ];

    const GRAPHICS: i32 = 10;
    const GAME: i32 = 11;
    const HELPER: i32 = 12;

    fn scene() -> [Load; 3] {
        [
            load(GRAPHICS, 76, Some(Role::Image)),
            load(GAME, 64, None),
            load(HELPER, 30, Some(Role::Helper)),
        ]
    }

    fn late(places: &mut Places<&Phone>, loads: &[Load]) {
        for _ in 0..PATIENCE {
            places.arrange(loads, true);
        }
    }

    #[test]
    fn android_is_left_alone_while_it_does_well() {
        let phone = Phone::new(ELITE);
        let mut places = phone.places();
        for _ in 0..10 {
            places.arrange(&scene(), false);
        }
        let mut served = scene();
        served[0].processor = 7;
        for _ in 0..10 {
            places.arrange(&served, true);
        }
        places.arrange(&scene(), true);
        places.arrange(&scene(), true);
        places.arrange(&served, true);
        places.arrange(&scene(), true);
        assert_eq!(phone.orders(), 0);
    }

    #[test]
    fn late_images_get_a_fast_processor_on_any_chip() {
        for chip in CHIPS {
            let phone = Phone::new(chip);
            let mut places = phone.places();
            let speed = |set: Set| chip[set.trailing_zeros() as usize];
            late(&mut places, &scene());
            assert_eq!(phone.of(GRAPHICS).count_ones(), 1);
            assert_eq!(speed(phone.of(GRAPHICS)), 1024);
            let rest = phone.of(HELPER);
            assert_eq!(rest & phone.of(GRAPHICS), 0);
            if places.seats == 2 {
                assert_eq!(phone.of(GAME).count_ones(), 1);
                assert_eq!(rest & phone.of(GAME), 0);
            } else {
                assert_eq!(phone.of(GAME), rest);
            }
            let big = (0..chip.len()).filter(|cpu| rest >> cpu & 1 == 1 && chip[*cpu] >= 512);
            assert!(big.count() >= 2 * places.seats, "{chip:?}");
        }
        assert_eq!(Phone::new(ELITE).places().seats, 2);
        assert_eq!(Phone::new(SNAPDRAGON_870).places().seats, 1);
    }

    #[test]
    fn nothing_is_kept_where_all_processors_are_alike_or_few() {
        for chip in [&[1024; 8][..], &[1024, 1024], &[300, 300, 300, 1024], &[]] {
            let phone = Phone::new(chip);
            let mut places = phone.places();
            late(&mut places, &scene());
            assert_eq!(phone.orders(), 0, "{chip:?}");
        }
    }

    #[test]
    fn places_are_given_back_once_nothing_is_heavy() {
        let phone = Phone::new(ELITE);
        let mut places = phone.places();
        late(&mut places, &scene());
        assert_ne!(phone.of(HELPER), phone.all);
        phone.start(13, phone.of(GRAPHICS));
        let mut loads = scene().to_vec();
        loads.push(load(13, 3, None));
        places.arrange(&loads, false);
        assert_eq!(phone.of(13), phone.of(HELPER));
        loads.iter_mut().for_each(|load| load.share = 5);
        places.arrange(&loads, false);
        phone.start(14, 1 << 7);
        loads.push(load(14, 3, None));
        places.arrange(&loads, false);
        for thread in [GRAPHICS, GAME, HELPER, 13, 14] {
            assert_eq!(phone.of(thread), phone.all, "{thread}");
        }
        phone.orders();
        places.arrange(&loads, false);
        assert_eq!(phone.orders(), 0);
    }

    #[test]
    fn what_the_game_chose_is_kept() {
        let phone = Phone::new(ELITE);
        phone.start(GAME, 0b1);
        phone.start(HELPER, 1 << 7);
        let mut places = phone.places();
        late(&mut places, &scene());
        assert_eq!((phone.of(GAME), phone.of(HELPER)), (0b1, 1 << 7));
        assert_eq!(phone.of(GRAPHICS).count_ones(), 1);
        drop(places);
        assert_eq!((phone.of(GAME), phone.of(HELPER)), (0b1, 1 << 7));
        assert_eq!(phone.of(GRAPHICS), phone.all);
    }

    #[test]
    fn a_system_that_refuses_changes_nothing() {
        let phone = Phone {
            refuses: true,
            ..Phone::new(ELITE)
        };
        let mut places = phone.places();
        late(&mut places, &scene());
        drop(places);
        assert_eq!(phone.of(GRAPHICS), phone.all);
    }

    #[test]
    fn the_heaviest_threads_of_the_images_are_chosen() {
        let scene = [
            load(12913, 79, Some(Role::Image)),
            load(12890, 47, None),
            load(12943, 33, None),
            load(12946, 29, None),
            load(12923, 11, Some(Role::Sound)),
        ];
        assert_eq!(choose(&scene, 2, |_| false), [12913, 12890]);
        assert_eq!(choose(&scene, 1, |_| false), [12913]);
        let helped = [load(1, 90, Some(Role::Helper)), load(2, 40, None)];
        assert_eq!(choose(&helped, 2, |_| false), [2]);
        assert!(choose(&[load(1, 30, None)], 2, |_| false).is_empty());
    }

    #[test]
    fn a_place_is_not_lost_for_a_little() {
        let close = [load(1, 50, None), load(2, 55, None)];
        assert_eq!(choose(&close, 1, |_| false), [2]);
        assert_eq!(choose(&close, 1, |thread| thread == 1), [1]);
        let calm = [load(1, 22, None)];
        assert_eq!(choose(&calm, 1, |thread| thread == 1), [1]);
    }
}
