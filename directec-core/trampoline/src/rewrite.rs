// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Decisions taken by the hooks. Nothing here allocates: the code also runs in
//! the child of a `fork` from a multithreaded process.

/// Bytes of a program needed by [`decide`].
pub const HEADER_LEN: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Hand over to the kernel unchanged, which also yields the right `errno`.
    Direct,
    ThroughLinker,
    /// Fail with `ENOEXEC` before anything is replaced.
    Refuse,
}

const SYSTEM_ROOTS: [&[u8]; 6] = [
    b"/system/",
    b"/system_ext/",
    b"/apex/",
    b"/vendor/",
    b"/product/",
    b"/odm/",
];

/// Chooses how to start `path`, given the first bytes of the file.
///
/// The linker only loads position-independent AArch64 programs and aborts on
/// others *after* the exec succeeded. Wine first tries `wine-preloader`, a
/// fixed-address executable, and relies on a failing `execv` to fall back to
/// the plain loader: the refusal must come from here.
pub fn decide(path: &[u8], header: &[u8]) -> Action {
    const ET_DYN: [u8; 2] = [3, 0];
    const EM_AARCH64: [u8; 2] = [183, 0];
    const CLASS64_LITTLE_ENDIAN: [u8; 2] = [2, 1];

    if SYSTEM_ROOTS.iter().any(|root| path.starts_with(root)) {
        return Action::Direct;
    }
    if header.len() < HEADER_LEN || !header.starts_with(b"\x7fELF") {
        return Action::Direct;
    }
    if header[4..6] == CLASS64_LITTLE_ENDIAN
        && header[16..18] == ET_DYN
        && header[18..20] == EM_AARCH64
    {
        Action::ThroughLinker
    } else {
        Action::Refuse
    }
}

/// Fills `out` with `linker, program, arguments[1..], end` and returns the
/// number of slots used, or `None` when `out` is too small.
///
/// `arguments[0]` is dropped: the linker passes the program path instead.
pub fn through_linker<T: Copy>(
    linker: T,
    program: T,
    arguments: &[T],
    end: T,
    out: &mut [T],
) -> Option<usize> {
    let rest = arguments.get(1..).unwrap_or_default();
    let used = rest.len() + 3;
    let out = out.get_mut(..used)?;
    out[0] = linker;
    out[1] = program;
    out[2..used - 1].copy_from_slice(rest);
    out[used - 1] = end;
    Some(used)
}

/// Writes the NUL-terminated `directory/file`, as tried by a `PATH` search. An
/// empty directory designates the current one. `None` when it does not fit.
pub fn search_candidate(directory: &[u8], file: &[u8], out: &mut [u8]) -> Option<usize> {
    let separator: &[u8] = if directory.is_empty() || directory.ends_with(b"/") {
        b""
    } else {
        b"/"
    };
    let mut used = 0;
    for part in [directory, separator, file, b"\0"] {
        out.get_mut(used..used + part.len())?.copy_from_slice(part);
        used += part.len();
    }
    Some(used)
}

/// Program behind a process started as `linker64 <program> …`.
///
/// `executable` is the target of `/proc/self/exe`, `cmdline` the content of
/// `/proc/self/cmdline`.
pub fn program_from_cmdline<'a>(executable: &[u8], cmdline: &'a [u8]) -> Option<&'a [u8]> {
    if !executable.ends_with(b"/linker64") {
        return None;
    }
    let program = cmdline.split(|&byte| byte == 0).nth(1)?;
    (!program.is_empty() && !program.starts_with(b"--")).then_some(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINE: &[u8] = b"/data/user/0/app/files/components/wine/11/lib/wine/aarch64-unix/wine";

    fn elf(class: u8, kind: u8, machine: u8) -> [u8; HEADER_LEN] {
        let mut header = [0; HEADER_LEN];
        header[..7].copy_from_slice(&[0x7f, b'E', b'L', b'F', class, 1, 1]);
        header[16] = kind;
        header[18] = machine;
        header
    }

    #[test]
    fn private_programs_go_through_the_linker() {
        assert_eq!(decide(WINE, &elf(2, 3, 183)), Action::ThroughLinker);
    }

    #[test]
    fn the_fixed_address_preloader_is_refused_so_that_wine_falls_back() {
        assert_eq!(decide(WINE, &elf(2, 2, 183)), Action::Refuse);
    }

    #[test]
    fn programs_of_other_processors_are_refused() {
        assert_eq!(decide(WINE, &elf(2, 3, 62)), Action::Refuse);
        assert_eq!(decide(WINE, &elf(1, 3, 40)), Action::Refuse);
    }

    #[test]
    fn system_programs_are_left_alone() {
        for path in [
            &b"/system/bin/linker64"[..],
            b"/apex/com.android.runtime/bin/linker64",
        ] {
            assert_eq!(decide(path, &elf(2, 3, 183)), Action::Direct);
        }
        // A look-alike prefix is not a system directory.
        assert_eq!(
            decide(b"/systemic/tool", &elf(2, 3, 183)),
            Action::ThroughLinker
        );
    }

    #[test]
    fn missing_short_or_foreign_files_get_their_error_from_the_kernel() {
        assert_eq!(decide(b"/data/none", b""), Action::Direct);
        assert_eq!(decide(b"/data/short", b"\x7fELF\x02\x01"), Action::Direct);
        assert_eq!(
            decide(b"/data/script", b"#!/system/bin/sh\necho hello\n"),
            Action::Direct
        );
    }

    #[test]
    fn arguments_keep_their_order_behind_the_linker() {
        let mut out = ["?"; 8];
        let used = through_linker("ld", "wine", &["argv0", "a.exe", "-w"], "END", &mut out);
        assert_eq!(used, Some(5));
        assert_eq!(out[..5], ["ld", "wine", "a.exe", "-w", "END"]);
    }

    #[test]
    fn an_empty_argument_list_is_valid_and_a_small_buffer_is_reported() {
        let mut out = ["?"; 3];
        assert_eq!(through_linker("ld", "p", &[], "END", &mut out), Some(3));
        assert_eq!(out, ["ld", "p", "END"]);
        assert_eq!(
            through_linker("ld", "p", &["0", "1"], "END", &mut out),
            None
        );
    }

    #[test]
    fn path_search_candidates() {
        let mut out = [0xff; 32];
        let mut candidate = |directory: &[u8]| {
            let used = search_candidate(directory, b"wineserver", &mut out).unwrap();
            out[..used].to_vec()
        };
        assert_eq!(candidate(b"/w/bin"), b"/w/bin/wineserver\0");
        assert_eq!(candidate(b"/w/bin/"), b"/w/bin/wineserver\0");
        assert_eq!(candidate(b""), b"wineserver\0");
        assert_eq!(search_candidate(b"/w", b"wineserver", &mut [0; 13]), None);
        assert_eq!(
            search_candidate(b"/w", b"wineserver", &mut [0; 14]),
            Some(14)
        );
    }

    #[test]
    fn the_program_is_recovered_from_the_command_line() {
        let linker = b"/apex/com.android.runtime/bin/linker64";
        assert_eq!(
            program_from_cmdline(linker, b"linker64\0/data/wine\0game.exe\0"),
            Some(&b"/data/wine"[..])
        );
        assert_eq!(program_from_cmdline(linker, b"linker64\0"), None);
        assert_eq!(program_from_cmdline(linker, b"linker64\0--list\0x\0"), None);
        assert_eq!(
            program_from_cmdline(b"/system/bin/app_process64", b"app\0x\0"),
            None
        );
    }
}
