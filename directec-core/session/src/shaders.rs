// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Compiles the known shaders of a game before it starts.

use crate::launch::{Host, Launch, Phase};
use directec_runtime::{process_name, LaunchPlan};
use directec_shader_delivery::library::Library;
use directec_shader_delivery::runner::{Ending, Observer, Runner};
use directec_shader_delivery::Result;
use std::cell::Cell;
use std::time::Duration;

/// Shipped as a library: Android only keeps those executable.
const PROGRAM: &str = "libdirectec_replay.so";
/// A driver takes some seconds for the largest shaders.
const PATIENCE: Duration = Duration::from_secs(30);
/// Each thread of a driver may need hundreds of megabytes.
const MOST_THREADS: usize = 6;

struct Player<'a, H> {
    host: &'a H,
    is_shown: Cell<bool>,
}

impl<H: Host> Observer for Player<'_, H> {
    fn is_cancelled(&self) -> bool {
        self.host.is_cancelled() || self.host.is_impatient()
    }

    fn progress(&self, done: usize, total: usize) {
        if !self.is_shown.replace(true) {
            self.host.enter(Phase::Shaders);
        }
        self.host.compiled(done, total);
    }
}

/// A game starts without its shaders rather than not at all.
pub fn prepare(launch: &Launch, plan: &LaunchPlan, host: &impl Host) {
    if !launch.settings.shader_delivery {
        return;
    }
    if let Err(error) = compile(launch, plan, host) {
        host.note(&format!("shaders not prepared: {error}"));
    }
}

fn compile(launch: &Launch, plan: &LaunchPlan, host: &impl Host) -> Result<()> {
    let player = Player {
        host,
        is_shown: Cell::new(false),
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let runner = Runner {
        program: &launch.layout.native_libs.join(PROGRAM),
        arguments: &[],
        environment: &plan.environment,
        folder: &launch.layout.tmp(),
        driver: &launch.stack.driver_name(&launch.build),
        // One is left to the display.
        threads: threads.saturating_sub(1).clamp(1, MOST_THREADS),
        process: &process_name(&launch.target),
        patience: PATIENCE,
    };
    let library = Library::new(&launch.layout.cache(&launch.fingerprint));
    for stack in library.current(&launch.stack.shader_stacks())? {
        stack.merge()?;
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
