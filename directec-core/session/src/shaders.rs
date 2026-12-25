// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::launch::{Host, Launch, Phase};
use directec_runtime::{process_name, LaunchPlan};
use directec_shader_delivery::library::{Editor, Library};
use directec_shader_delivery::runner::{Ending, Observer, Runner};
use directec_shader_delivery::Result;
use std::cell::Cell;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

const PROGRAM: &str = "libdirectec_replay.so";
const PATIENCE: Duration = Duration::from_secs(30);
const MEMORY_OF_A_THREAD: u64 = 2 << 20;

struct Player<'a, H> {
    host: &'a H,
    is_shown: Cell<bool>,
    end: Option<Instant>,
}

fn threads(processors: usize, meminfo: &str) -> usize {
    let total = (meminfo.lines()).find_map(|line| line.strip_prefix("MemTotal:"));
    let total = total.and_then(|text| text.split_ascii_whitespace().next()?.parse::<u64>().ok());
    let affordable = total.unwrap_or(0).div_ceil(MEMORY_OF_A_THREAD);
    let affordable = usize::try_from(affordable).unwrap_or(usize::MAX);
    processors.saturating_sub(1).min(affordable).max(1)
}

impl<H: Host> Observer for Player<'_, H> {
    fn is_cancelled(&self) -> bool {
        let is_late = || self.end.is_some_and(|end| Instant::now() >= end);
        self.host.is_cancelled() || self.host.is_impatient() || is_late()
    }

    fn progress(&self, done: usize, total: usize) {
        if !self.is_shown.replace(true) {
            self.host.enter(Phase::Shaders);
        }
        self.host.compiled(done, total);
    }
}

const REPLACEMENT: &str = "DSD_OVERRIDE_DB";

pub fn prepare(
    launch: &Launch,
    plan: &LaunchPlan,
    host: &impl Host,
    limit: Option<Duration>,
) -> Option<Editor> {
    if !launch.settings.shader_delivery {
        return None;
    }
    let replacement = plan.environment.get(REPLACEMENT).map(Path::new);
    if let Some(folder) = replacement {
        host.note(&format!(
            "shaders of {} instead of the shared ones",
            folder.display()
        ));
    }
    let library = Library::new(&launch.layout.cache(&launch.fingerprint)).replaced_by(replacement);
    let editor = match library.editor() {
        Ok(editor) => editor,
        Err(error) => {
            host.note(&format!("shaders left as they are: {error}"));
            return None;
        }
    };
    if let Err(error) = compile(launch, plan, host, (&library, &editor), limit) {
        host.note(&format!("shaders not prepared: {error}"));
    }
    Some(editor)
}

fn compile(
    launch: &Launch,
    plan: &LaunchPlan,
    host: &impl Host,
    (library, editor): (&Library, &Editor),
    limit: Option<Duration>,
) -> Result<()> {
    let player = Player {
        host,
        is_shown: Cell::new(false),
        end: limit.map(|limit| Instant::now() + limit),
    };
    let processors = std::thread::available_parallelism().map_or(1, usize::from);
    let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let runner = Runner {
        program: &launch.layout.native_libs.join(PROGRAM),
        arguments: &[],
        environment: &plan.environment,
        folder: &launch.layout.tmp(),
        driver: &launch.stack.driver_name(&launch.build),
        threads: threads(processors, &meminfo),
        process: &process_name(&launch.target),
        patience: PATIENCE,
    };
    let stacks = library.current(&launch.stack.shader_stacks())?;
    library.forget(&stacks, SystemTime::now(), editor)?;
    for stack in stacks {
        stack.merge(editor)?;
        match runner.prepare(&stack, &player)? {
            Ending::Complete => {}
            Ending::Cancelled => break,
            Ending::Unstable => host.note(&format!(
                "the driver crashes on the shaders of {}: they are left to the game",
                stack.name
            )),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_with_more_memory_compiles_more_at_once() {
        let of = |kibibytes: u64| threads(8, &format!("MemTotal: {kibibytes} kB\nMemFree: 9 kB"));
        let phones = [5_700_000, 7_600_000, 11_500_000, 15_300_000, 23_600_000];
        assert_eq!(phones.map(of), [3, 4, 6, 7, 7]);
        assert_eq!(threads(8, ""), 1);
        assert_eq!(threads(1, "MemTotal: 23600000 kB"), 1);
    }
}
