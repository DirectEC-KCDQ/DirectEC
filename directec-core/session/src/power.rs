// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use directec_auto_profiler::PowerMode;
use std::fs;
use std::path::Path;

pub(crate) const HIGH: i32 = directec_cores::Power::PERFORMANCE_NICE;
const FEWEST: usize = 4;

pub fn apply(mode: PowerMode) {
    match mode {
        PowerMode::Balanced => {}
        PowerMode::Performance => {
            let result = unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, HIGH) };
            let actual = fs::read_to_string("/proc/thread-self/stat")
                .ok()
                .and_then(|line| {
                    line.rsplit_once(')')?
                        .1
                        .split_ascii_whitespace()
                        .nth(16)?
                        .parse::<i32>()
                        .ok()
                });
            directec_flux::tell!(
                "performance_base",
                requested = HIGH,
                obtained = actual.unwrap_or(20),
                measured = actual.is_some(),
                granted = result == 0 && actual == Some(HIGH)
            );
        }
        PowerMode::Battery => {
            let speeds = speeds(Path::new("/sys/devices/system/cpu"));
            if let Some(slower) = without_fastest(&speeds) {
                run_on(&slower);
            }
        }
    }
}

fn speeds(folder: &Path) -> Vec<(usize, u64)> {
    let read = |path: &Path| fs::read_to_string(path).ok()?.trim().parse().ok();
    (0..)
        .map_while(|cpu| {
            let folder = folder.join(format!("cpu{cpu}"));
            let speed = read(&folder.join("cpu_capacity"))
                .or_else(|| read(&folder.join("cpufreq/cpuinfo_max_freq")));
            speed.map(|speed| (cpu, speed))
        })
        .collect()
}

fn without_fastest(speeds: &[(usize, u64)]) -> Option<Vec<usize>> {
    let best = speeds.iter().map(|&(_, speed)| speed).max()?;
    let slower: Vec<_> = (speeds.iter())
        .filter(|&&(_, speed)| speed < best)
        .map(|&(cpu, _)| cpu)
        .collect();
    (slower.len() >= FEWEST).then_some(slower)
}

fn run_on(processors: &[usize]) {
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        for &cpu in processors {
            libc::CPU_SET(cpu, &mut set);
        }
        libc::sched_setaffinity(0, size_of::<libc::cpu_set_t>(), &set);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_power_leaves_out_the_fastest_processors() {
        let folder = tempfile::tempdir().unwrap();
        for cpu in 0..8 {
            let cpu_folder = folder.path().join(format!("cpu{cpu}"));
            fs::create_dir(&cpu_folder).unwrap();
            let capacity = if cpu < 6 { "762\n" } else { "1024\n" };
            fs::write(cpu_folder.join("cpu_capacity"), capacity).unwrap();
        }
        let phone = speeds(folder.path());
        assert_eq!(phone.len(), 8);
        assert_eq!(without_fastest(&phone), Some((0..6).collect()));
    }

    #[test]
    fn enough_processors_are_left() {
        let phone = [
            (0, 400),
            (1, 400),
            (2, 400),
            (3, 1024),
            (4, 1024),
            (5, 1024),
            (6, 1024),
        ];
        assert_eq!(without_fastest(&phone), None);
        assert_eq!(without_fastest(&[(0, 5), (1, 5), (2, 5), (3, 5)]), None);
        assert_eq!(without_fastest(&[]), None);
    }
}
