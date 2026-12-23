// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What a task manager shows of the programs of a session, and what it does to
//! them. Wine follows: its server notices the end of a program, whoever ends it.

use crate::power::HIGH;
use crate::process::{is_guest, processes};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::time::{Duration, Instant};

/// Half as much processor time as the others when they compete.
const LOW: i32 = 10;
const DEEPEST: usize = 64;
/// Left to a program to end by itself, then to the system to end it.
const GRACE: Duration = Duration::from_secs(1);
/// A thread in the middle of a disk access only stops after it.
const STOP: Duration = Duration::from_millis(500);
/// Keeps the state of Windows. Without it every program ends.
const SERVER: &str = "wineserver";
/// Started by Windows itself.
const SYSTEM: [&str; 13] = [
    SERVER,
    "conhost.exe",
    "explorer.exe",
    "plugplay.exe",
    "rpcss.exe",
    "services.exe",
    "spoolsv.exe",
    "start.exe",
    "svchost.exe",
    "tabtip.exe",
    "winedevice.exe",
    "wineboot.exe",
    "winemenubuilder.exe",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Task {
    /// Given by Android, not the one Windows shows.
    pub id: i32,
    pub name: String,
    /// Part of Windows rather than of the game.
    pub is_system: bool,
    /// Whether ending it alone makes sense.
    pub can_end: bool,
    pub threads: u32,
    /// Bytes that nothing else shares.
    pub memory: u64,
    /// Those the system compressed, or wrote elsewhere.
    pub swapped: u64,
    /// Processor time since the start, in milliseconds, all processors added.
    pub cpu_ms: u64,
    /// From -20, the first served, to 19.
    pub nice: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Activity {
    Running,
    Waiting,
    /// Waits for the disk or a driver, and nothing can interrupt it.
    Blocked,
    Stopped,
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Thread {
    pub id: i32,
    pub name: String,
    pub activity: Activity,
    pub cpu_ms: u64,
    pub nice: i32,
}

/// Where a function will continue once the one above it returns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Frame {
    /// None for code made in memory, as what FEX translates.
    pub module: Option<String>,
    /// From the start of the module, or of the memory. In hexadecimal.
    pub offset: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stack {
    pub frames: Vec<Frame>,
    /// Bytes in use.
    pub used: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Priority {
    Low,
    Normal,
    High,
}

impl Priority {
    fn nice(self) -> i32 {
        match self {
            Self::Low => LOW,
            Self::Normal => 0,
            Self::High => HIGH,
        }
    }
}

struct Stat {
    name: String,
    activity: Activity,
    cpu_ms: u64,
    nice: i32,
    threads: u32,
}

fn parse_stat(line: &str, ticks: u64) -> Option<Stat> {
    // The name may hold spaces and parentheses.
    let (before, after) = line.rsplit_once(')')?;
    let name = before.split_once('(')?.1.to_owned();
    let fields: Vec<&str> = after.split_ascii_whitespace().collect();
    let number = |at: usize| fields.get(at)?.parse::<u64>().ok();
    Some(Stat {
        name,
        activity: match *fields.first()? {
            "R" => Activity::Running,
            "D" => Activity::Blocked,
            "T" | "t" => Activity::Stopped,
            "Z" | "X" => Activity::Ended,
            _ => Activity::Waiting,
        },
        cpu_ms: (number(11)? + number(12)?) * 1000 / ticks,
        nice: fields.get(16)?.parse().ok()?,
        threads: fields.get(17)?.parse().ok()?,
    })
}

fn stat(folder: &str) -> Option<Stat> {
    // SAFETY: only reads a number of the system.
    let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    let line = fs::read(format!("{folder}/stat")).ok()?;
    let ticks = u64::try_from(ticks).ok().filter(|ticks| *ticks > 0)?;
    parse_stat(&String::from_utf8_lossy(&line), ticks)
}

/// The Windows program among the arguments, else the program itself.
fn program_name(arguments: &[u8]) -> Option<String> {
    let arguments: Vec<_> = (arguments.split(|byte| *byte == 0))
        .map(String::from_utf8_lossy)
        .filter(|argument| !argument.is_empty())
        .collect();
    let windows = (arguments.iter()).find(|one| one.to_ascii_lowercase().ends_with(".exe"));
    // The first one is the linker of Android.
    let path = windows.or(arguments.get(1)).or(arguments.first())?;
    let name = path.rsplit(['/', '\\']).next()?;
    (!name.is_empty()).then(|| name.to_owned())
}

/// Bytes, from a line such as `RssAnon:   1024 kB`.
fn kilobytes(status: &str, name: &str) -> Option<u64> {
    let line = status.lines().find_map(|line| line.strip_prefix(name))?;
    let number = line.trim_start_matches(':').trim().strip_suffix("kB")?;
    Some(number.trim().parse::<u64>().ok()? * 1024)
}

fn describe(id: i32) -> Option<Task> {
    let folder = format!("/proc/{id}");
    let stat = stat(&folder)?;
    if stat.activity == Activity::Ended {
        return None;
    }
    let arguments = fs::read(format!("{folder}/cmdline")).ok()?;
    let status = fs::read_to_string(format!("{folder}/status")).ok()?;
    let name = program_name(&arguments).unwrap_or(stat.name);
    let is = |known: &&str| name.eq_ignore_ascii_case(known);
    Some(Task {
        id,
        is_system: SYSTEM.iter().any(is),
        can_end: !is(&SERVER),
        name,
        threads: stat.threads,
        memory: kilobytes(&status, "RssAnon")
            .or_else(|| kilobytes(&status, "VmRSS"))
            .unwrap_or(0),
        swapped: kilobytes(&status, "VmSwap").unwrap_or(0),
        cpu_ms: stat.cpu_ms,
        nice: stat.nice,
    })
}

/// Nothing outside of the session can be reached, whatever the number.
fn check(id: i32, is_guest: &impl Fn(&Path) -> bool) -> io::Result<()> {
    if processes(is_guest).contains(&id) {
        return Ok(());
    }
    Err(io::Error::new(io::ErrorKind::NotFound, "no such program"))
}

pub fn list() -> Vec<Task> {
    processes(&is_guest)
        .into_iter()
        .filter_map(describe)
        .collect()
}

pub fn threads(id: i32) -> io::Result<Vec<Thread>> {
    check(id, &is_guest)?;
    threads_of(id)
}

fn threads_of(id: i32) -> io::Result<Vec<Thread>> {
    let entries = fs::read_dir(format!("/proc/{id}/task"))?.flatten();
    let threads = entries.filter_map(|entry| {
        let thread: i32 = entry.file_name().to_str()?.parse().ok()?;
        let stat = stat(&format!("/proc/{id}/task/{thread}"))?;
        Some(Thread {
            id: thread,
            name: stat.name,
            activity: stat.activity,
            cpu_ms: stat.cpu_ms,
            nice: stat.nice,
        })
    });
    Ok(threads.collect())
}

/// Ends a program without asking it, as the task manager of Windows does.
pub fn end(id: i32) -> io::Result<()> {
    end_if(id, is_guest)
}

fn end_if(id: i32, is_guest: impl Fn(&Path) -> bool) -> io::Result<()> {
    check(id, &is_guest)?;
    if describe(id).is_some_and(|task| !task.can_end) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    for signal in [libc::SIGTERM, libc::SIGKILL] {
        // SAFETY: no memory is involved, and the program is one of the session.
        if unsafe { libc::kill(id, signal) } != 0 {
            let error = io::Error::last_os_error();
            // Gone meanwhile.
            let is_gone = error.raw_os_error() == Some(libc::ESRCH);
            return if is_gone { Ok(()) } else { Err(error) };
        }
        let start = Instant::now();
        while start.elapsed() < GRACE {
            if describe(id).is_none() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    Err(io::ErrorKind::TimedOut.into())
}

/// For all the threads of a program, and those they will start.
pub fn set_priority(id: i32, priority: Priority) -> io::Result<()> {
    check(id, &is_guest)?;
    set_priority_of(id, priority)
}

fn set_priority_of(id: i32, priority: Priority) -> io::Result<()> {
    for thread in threads_of(id)? {
        // SAFETY: no memory is involved. A thread is named like a process there.
        let result =
            unsafe { libc::setpriority(libc::PRIO_PROCESS, thread.id as _, priority.nice()) };
        if result != 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                return Err(error);
            }
        }
    }
    Ok(())
}

/// What a thread is doing. It is stopped for less than a millisecond.
pub fn stack(id: i32, thread: i32) -> io::Result<Stack> {
    check(id, &is_guest)?;
    stack_of(id, thread)
}

fn stack_of(id: i32, thread: i32) -> io::Result<Stack> {
    if !Path::new(&format!("/proc/{id}/task/{thread}")).exists() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no such thread"));
    }
    // The system lets go of the thread when the one that holds it ends, whatever happens.
    std::thread::scope(|scope| {
        let reader = std::thread::Builder::new()
            .name("directec-stack".into())
            .spawn_scoped(scope, || walk(id, thread))?;
        (reader.join()).unwrap_or_else(|_| Err(io::ErrorKind::Other.into()))
    })
}

struct Registers {
    code: u64,
    stack: u64,
    frame: u64,
}

fn walk(id: i32, thread: i32) -> io::Result<Stack> {
    let memory = fs::File::open(format!("/proc/{id}/mem"))?;
    let registers = stop(thread)?;
    // The high bits may hold a signature of the address.
    let address = |value: u64| value & 0xffff_ffff_ffff;
    let read = |at: u64| {
        let mut bytes = [0; 8];
        memory.read_exact_at(&mut bytes, at).ok()?;
        Some(u64::from_le_bytes(bytes))
    };
    let mut places = vec![address(registers.code)];
    let mut frame = registers.frame;
    while places.len() < DEEPEST && frame != 0 && frame % 8 == 0 {
        let (Some(next), Some(code)) = (read(frame), read(frame + 8)) else {
            break;
        };
        if code == 0 {
            break;
        }
        places.push(address(code));
        // A stack only goes one way: anything else is not a frame.
        if next <= frame {
            break;
        }
        frame = next;
    }
    let maps = fs::read_to_string(format!("/proc/{id}/maps"));
    // SAFETY: the thread was stopped by this one. Its memory is not touched.
    unsafe { libc::ptrace(libc::PTRACE_DETACH, thread, NOTHING, NOTHING) };
    let regions = parse_maps(&maps?);
    let region = |at: u64| {
        regions
            .iter()
            .find(|one| (one.start..one.end).contains(&at))
    };
    let frames = places.into_iter().map(|at| {
        let found = region(at);
        let offset = found.map_or(at, |one| at - one.start + one.offset);
        Frame {
            module: found.and_then(|one| one.name.clone()),
            offset: format!("{offset:x}"),
        }
    });
    Ok(Stack {
        frames: frames.collect(),
        used: region(registers.stack).map_or(0, |one| one.end - registers.stack),
    })
}

struct Region {
    start: u64,
    end: u64,
    offset: u64,
    /// Of its file.
    name: Option<String>,
}

fn parse_maps(text: &str) -> Vec<Region> {
    let hexadecimal = |text: &str| u64::from_str_radix(text, 16).ok();
    let parse = |line: &str| {
        let mut fields = line.splitn(6, ' ');
        let (start, end) = fields.next()?.split_once('-')?;
        let offset = fields.nth(1)?;
        let path = fields.nth(2).unwrap_or_default().trim_start();
        Some(Region {
            start: hexadecimal(start)?,
            end: hexadecimal(end)?,
            offset: hexadecimal(offset)?,
            name: (path.starts_with('/'))
                .then(|| path.trim_end_matches(" (deleted)").rsplit('/').next())
                .flatten()
                .map(str::to_owned),
        })
    };
    text.lines().filter_map(parse).collect()
}

#[cfg(target_arch = "aarch64")]
fn registers(raw: &libc::user_regs_struct) -> Registers {
    Registers {
        code: raw.pc,
        stack: raw.sp,
        frame: raw.regs[29],
    }
}

#[cfg(target_arch = "x86_64")]
fn registers(raw: &libc::user_regs_struct) -> Registers {
    Registers {
        code: raw.rip,
        stack: raw.rsp,
        frame: raw.rbp,
    }
}

/// Requests of Linux that `libc` does not name for Android.
const SEIZE: u32 = 0x4206;
const INTERRUPT: u32 = 0x4207;
const NOTHING: *mut libc::c_void = std::ptr::null_mut();

/// Holds a thread until this one lets it go, or ends.
fn stop(thread: i32) -> io::Result<Registers> {
    const REGISTERS: usize = 1;
    // SAFETY: the only memory written is `status`, `raw` and `vector`, which live
    // through the calls and have the size they announce. Zeros are valid registers.
    unsafe {
        if libc::ptrace(SEIZE as _, thread, NOTHING, NOTHING) != 0
            || libc::ptrace(INTERRUPT as _, thread, NOTHING, NOTHING) != 0
        {
            return Err(io::Error::last_os_error());
        }
        let start = Instant::now();
        let mut status = 0;
        loop {
            match libc::waitpid(thread, &mut status, libc::__WALL | libc::WNOHANG) {
                0 if start.elapsed() < STOP => std::thread::sleep(Duration::from_micros(200)),
                0 => return Err(io::ErrorKind::TimedOut.into()),
                done if done == thread && libc::WIFSTOPPED(status) => break,
                done if done == thread => return Err(io::ErrorKind::NotFound.into()),
                _ => return Err(io::Error::last_os_error()),
            }
        }
        let mut raw: libc::user_regs_struct = std::mem::zeroed();
        let mut vector = libc::iovec {
            iov_base: (&raw mut raw).cast(),
            iov_len: size_of_val(&raw),
        };
        if libc::ptrace(libc::PTRACE_GETREGSET, thread, REGISTERS, &raw mut vector) != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(registers(&raw))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    struct Sleeper(Child);

    impl Sleeper {
        fn start() -> Self {
            let child = Command::new("sleep").arg("60").stdin(Stdio::null()).spawn();
            let sleeper = Self(child.unwrap());
            // Until it is no longer a copy of this program.
            while threads_of(sleeper.id()).unwrap()[0].name != "sleep" {
                std::thread::sleep(Duration::from_millis(5));
            }
            sleeper
        }

        fn id(&self) -> i32 {
            self.0.id().try_into().unwrap()
        }
    }

    impl Drop for Sleeper {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn a_line_of_the_system_is_understood() {
        let line = "42 (a (b) c) S 1 42 42 0 -1 4194560 1 0 0 0 150 50 0 0 12 -8 7 0 99 0 0";
        let stat = parse_stat(line, 100).unwrap();
        assert_eq!(stat.name, "a (b) c");
        assert_eq!(stat.activity, Activity::Waiting);
        assert_eq!((stat.cpu_ms, stat.nice, stat.threads), (2_000, -8, 7));
        assert!(parse_stat("42 (cut) S 1", 100).is_none());
        let status = "VmRSS:\t   900 kB\nRssAnon:\t    512 kB\nVmSwap:\t       0 kB\n";
        assert_eq!(kilobytes(status, "RssAnon"), Some(512 * 1024));
        assert_eq!(kilobytes(status, "RssFile"), None);
    }

    #[test]
    fn programs_have_the_name_windows_gives_them() {
        let name = |arguments: &[u8]| program_name(arguments).unwrap();
        let game = b"/system/bin/linker64\0/data/wine\0G:\\bin\\Game.EXE\0-w\0";
        assert_eq!(name(game), "Game.EXE");
        assert_eq!(
            name(b"/system/bin/linker64\0/data/bin/wineserver\0"),
            SERVER
        );
        assert_eq!(program_name(b""), None);
    }

    #[test]
    fn regions_keep_the_name_of_their_file() {
        let maps = "1000-3000 r-xp 00002000 fe:01 12   /data/a b/ntdll.dll\n\
                    5000-6000 rwxp 00000000 00:00 0 \n\
                    7000-8000 rw-p 00000000 00:00 0    [stack]\n";
        let regions = parse_maps(maps);
        assert_eq!(regions.len(), 3);
        assert_eq!(regions[0].name.as_deref(), Some("ntdll.dll"));
        assert_eq!((regions[0].start, regions[0].offset), (0x1000, 0x2000));
        assert_eq!((&regions[1].name, &regions[2].name), (&None, &None));
    }

    #[test]
    fn a_program_is_described_slowed_down_and_ended() {
        let mut sleeper = Sleeper::start();
        let id = sleeper.id();
        let task = describe(id).unwrap();
        assert_eq!((task.threads, task.can_end), (1, true));
        assert!(task.memory > 0);
        set_priority_of(id, Priority::Low).unwrap();
        assert_eq!(describe(id).unwrap().nice, LOW);
        assert!(end_if(id, |_: &Path| false).is_err());
        assert!(describe(id).is_some());
        end_if(id, |path: &Path| !path.as_os_str().is_empty()).unwrap();
        assert!(!sleeper.0.wait().unwrap().success());
        assert!(describe(id).is_none());
    }

    /// The state of the programs is the same before and after.
    #[test]
    fn the_stack_of_a_thread_is_read_without_ending_it() {
        let mut sleeper = Sleeper::start();
        let id = sleeper.id();
        let stack = stack_of(id, id).unwrap();
        assert!(stack.frames[0].module.is_some(), "{stack:?}");
        assert!(stack.used > 0);
        assert!(stack_of(id, 1).is_err());
        assert!(sleeper.0.try_wait().unwrap().is_none());
        assert_eq!(describe(id).unwrap().id, id);
        assert_ne!(threads_of(id).unwrap()[0].activity, Activity::Stopped);
    }
}
