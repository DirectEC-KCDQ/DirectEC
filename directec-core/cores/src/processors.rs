// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use std::fs;
use std::path::Path;

pub const FOLDER: &str = "/sys/devices/system/cpu";

pub type Set = u64;

pub fn speeds(folder: &Path) -> Vec<(usize, u64)> {
    let read = |path: &Path| fs::read_to_string(path).ok()?.trim().parse().ok();
    (0..Set::BITS as usize)
        .map_while(|cpu| {
            let folder = folder.join(format!("cpu{cpu}"));
            let speed = read(&folder.join("cpu_capacity"))
                .or_else(|| read(&folder.join("cpufreq/cpuinfo_max_freq")));
            speed.map(|speed| (cpu, speed))
        })
        .collect()
}

pub fn compilers(speeds: &[(usize, u64)]) -> Option<usize> {
    const FEWEST: usize = 3;
    let fastest = speeds.iter().map(|(_, speed)| *speed).max()?;
    let fast = speeds.iter().filter(|(_, speed)| speed * 2 > fastest);
    let count = fast.count();
    (count < speeds.len()).then_some(count.max(FEWEST))
}

pub fn allowed(thread: i32) -> Option<Set> {
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        if libc::sched_getaffinity(thread, size_of::<libc::cpu_set_t>(), &mut set) != 0 {
            return None;
        }
        let is_in = |cpu: &u32| libc::CPU_ISSET(*cpu as usize, &set);
        Some((0..Set::BITS).filter(is_in).map(|cpu| 1 << cpu).sum())
    }
}

pub fn allow(thread: i32, processors: Set) -> bool {
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        for cpu in (0..Set::BITS).filter(|cpu| processors >> cpu & 1 == 1) {
            libc::CPU_SET(cpu as usize, &mut set);
        }
        libc::sched_setaffinity(thread, size_of::<libc::cpu_set_t>(), &set) == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_goes_where_it_is_told() {
        let all = allowed(0).unwrap();
        let one = all & all.wrapping_neg();
        assert!(allow(0, one));
        assert_eq!(allowed(0), Some(one));
        assert!(allow(0, all));
        assert_eq!(allowed(0), Some(all));
        assert!(!allow(0, 0));
        assert_eq!(allowed(i32::MAX), None);
    }

    #[test]
    fn shaders_leave_the_fast_processors_to_the_game() {
        let count =
            |speeds: &[u64]| compilers(&speeds.iter().copied().enumerate().collect::<Vec<_>>());
        assert_eq!(count(&[325, 325, 325, 325, 870, 870, 870, 1024]), Some(4));
        assert_eq!(count(&[280, 280, 820, 820, 820, 700, 700, 1024]), Some(6));
        assert_eq!(count(&[762, 762, 762, 762, 762, 762, 1024, 1024]), None);
        assert_eq!(count(&[300, 300, 300, 300, 300, 300, 1024, 1024]), Some(3));
        assert_eq!(count(&[]), None);
    }

    #[test]
    fn a_phone_that_hides_its_capacities_still_tells_its_frequencies() {
        let folder = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = folder.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write("cpu0/cpu_capacity", "379\n");
        write("cpu1/cpufreq/cpuinfo_max_freq", "3302400\n");
        write("cpu3/cpu_capacity", "1024\n");
        assert_eq!(speeds(folder.path()), [(0, 379), (1, 3_302_400)]);
    }
}
