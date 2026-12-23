# 1. Launch native programs through the system linker

Date: 2026-12-22. Status: accepted.

## Context

DirectEC targets SDK 36. Since target SDK 29, SELinux denies `execve` on files of
the private storage (`app_data_file`, `execute_no_trans`). Wine starts its loader
and `wineserver` from there.

## Decision

Processes are started as `/system/bin/linker64 <program> <arguments>`, and
`directec-core/trampoline` is preloaded so that the processes Wine starts itself
follow the same route.

## Evidence

- AOSP `untrusted_app_all.te` allows `system_linker_exec:file execute_no_trans`
  and `app_data_file:file { r_file_perms execute }`.
- AOSP `linker_main.cpp` accepts a program as first argument, requires an absolute
  path, and only loads `ET_DYN` files.
- In the Proton 11.0-3 ARM64EC package, the loader calls
  `realpath("/proc/self/exe")`; `ntdll.so` imports `execv`, `execvp`,
  `posix_spawn`, `readlink` and `realpath`; `wineserver` imports `execvp`,
  `readlink` and `realpath`.
- `wine-preloader` is an `ET_EXEC` file. The linker would abort after the exec had
  succeeded, so Wine could not fall back to its plain loader.

## Consequences

- The trampoline refuses non-`ET_DYN` programs with `ENOEXEC` before the exec.
- `/proc/self/exe` is answered with the real program.
- The filter of Android sends `SIGSYS` for the system calls it does not know, such as
  `futex_waitv`, which `wineserver` tries when it starts. The trampoline turns them into
  `ENOSYS`. (`SECCOMP_ALLOWLIST_COMMON.TXT` and `SECCOMP_ALLOWLIST_APP.TXT` of bionic do
  not list it.)
- Scripts and variadic `execl*` functions are not handled: nothing in the stack
  uses them. New native components must be checked for them.
- Not yet run on a device.
