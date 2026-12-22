// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! `directec-replay <job>`: compiles the pipelines a job lists, in a process of its own.
//!
//! Drivers crash on some of them: whoever started this program reads which ones on its
//! output, and starts it again without them. It stops when its input is closed. The job
//! has one `name value` per line, and the output one event per line:
//!
//! - `begin <thread> <index>`: the driver receives a pipeline of the job;
//! - `end <thread> <index> <compiled|unsupported|failed>`;
//! - `done`.

#[cfg(any(target_os = "android", target_os = "linux"))]
mod program {
    use directec_shader_engine::{enter_sandbox, replay, Outcome, Pipeline, Pipelines};
    use directec_shader_engine::{Replay, Watcher};
    use std::error::Error;
    use std::ffi::CString;
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicBool, Ordering};

    static IS_CANCELLED: AtomicBool = AtomicBool::new(false);

    struct Job {
        /// Name of the process of the game, after which the shaders are kept.
        program: String,
        replay: Replay,
    }

    fn pipeline(text: &str) -> Option<Pipeline> {
        let (kind, hash) = text.split_once('.')?;
        Some(Pipeline {
            kind: match kind {
                "6" => Pipelines::Graphics,
                "7" => Pipelines::Compute,
                "9" => Pipelines::RayTracing,
                _ => return None,
            },
            hash: u64::from_str_radix(hash, 16).ok()?,
        })
    }

    fn parse(text: &str) -> Option<Job> {
        let mut job = Job {
            program: String::new(),
            replay: Replay {
                archives: Vec::new(),
                application: None,
                pipelines: Vec::new(),
                threads: 1,
            },
        };
        let replay = &mut job.replay;
        for line in text.lines() {
            let (name, value) = line.split_once(' ')?;
            match name {
                "program" => job.program = value.into(),
                "archive" => replay.archives.push(value.into()),
                "application" => replay.application = Some(u64::from_str_radix(value, 16).ok()?),
                "threads" => replay.threads = value.parse().ok()?,
                "pipeline" => replay.pipelines.push(pipeline(value)?),
                _ => return None,
            }
        }
        Some(job)
    }

    /// Each line is written at once: the next moment may be the last one.
    fn tell(line: std::fmt::Arguments<'_>) {
        let line = format!("{line}\n");
        if std::io::stdout().lock().write_all(line.as_bytes()).is_err() {
            IS_CANCELLED.store(true, Ordering::Relaxed);
        }
    }

    struct Output;

    impl Watcher for Output {
        fn begin(&self, thread: usize, index: usize) {
            tell(format_args!("begin {thread} {index}"));
        }

        fn end(&self, thread: usize, index: usize, outcome: Outcome) {
            let outcome = match outcome {
                Outcome::Compiled => "compiled",
                Outcome::Unsupported => "unsupported",
                Outcome::Failed => "failed",
            };
            tell(format_args!("end {thread} {index} {outcome}"));
        }

        fn is_cancelled(&self) -> bool {
            IS_CANCELLED.load(Ordering::Relaxed)
        }
    }

    pub fn main() -> Result<(), Box<dyn Error>> {
        let path = std::env::args_os().nth(1).ok_or("no job")?;
        let job = parse(&std::fs::read_to_string(path)?).ok_or("invalid job")?;
        let name = CString::new(job.program)?;
        // SAFETY: the name is a valid string.
        unsafe { libc::prctl(libc::PR_SET_NAME, name.as_ptr()) };
        enter_sandbox()?;
        std::thread::spawn(|| {
            let mut byte = [0];
            while matches!(std::io::stdin().read(&mut byte), Ok(1)) {}
            IS_CANCELLED.store(true, Ordering::Relaxed);
        });
        replay(&job.replay, &Output)?;
        tell(format_args!("done"));
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_job_is_read_line_by_line() {
            let job = parse(
                "program Devil May Cry.e\narchive /a b/c.foz\napplication bfbd21c4b3c99de4\n\
                 threads 6\npipeline 6.89a0995b2ae049e0\npipeline 7.0000000000000001\n",
            )
            .unwrap();
            assert_eq!(job.program, "Devil May Cry.e");
            assert_eq!(job.replay.archives[0].to_str(), Some("/a b/c.foz"));
            assert_eq!(job.replay.application, Some(0xbfbd_21c4_b3c9_9de4));
            assert_eq!(job.replay.threads, 6);
            assert_eq!(job.replay.pipelines[1].kind, Pipelines::Compute);
            assert_eq!(job.replay.pipelines[0].hash, 0x89a0_995b_2ae0_49e0);
            for wrong in ["pipeline 4.0", "threads x", "other 1", "pipeline"] {
                assert!(parse(wrong).is_none(), "{wrong}");
            }
        }
    }
}

#[cfg(any(target_os = "android", target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    program::main()
}

#[cfg(not(any(target_os = "android", target_os = "linux")))]
fn main() {}
