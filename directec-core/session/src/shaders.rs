// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::launch::{Host, Launch, Phase};
use directec_runtime::{process_name, LaunchPlan};
use directec_shader_delivery::library::{Editor, Library};
use directec_shader_delivery::runner::{Ending, Observer, Runner};
use directec_shader_delivery::Result;
use std::cell::Cell;
use std::path::Path;
use std::time::{Duration, SystemTime};

const PROGRAM: &str = "libdirectec_replay.so";
const PATIENCE: Duration = Duration::from_secs(30);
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

const REPLACEMENT: &str = "DSD_OVERRIDE_DB";

pub fn prepare(launch: &Launch, plan: &LaunchPlan, host: &impl Host) -> Option<Editor> {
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
    if let Err(error) = compile(launch, plan, host, &library, &editor) {
        host.note(&format!("shaders not prepared: {error}"));
    }
    Some(editor)
}

fn compile(
    launch: &Launch,
    plan: &LaunchPlan,
    host: &impl Host,
    library: &Library,
    editor: &Editor,
) -> Result<()> {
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
        threads: threads.saturating_sub(1).clamp(1, MOST_THREADS),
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
