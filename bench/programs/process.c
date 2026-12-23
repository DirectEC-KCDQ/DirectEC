// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Launchers, installers and games that start other programs, and talk to them.
#include "check.h"
#include <tlhelp32.h>

int child_main(int count, char **arguments)
{
    char text[256], pipe[64];
    DWORD size;

    if (count < 1) return 90;
    if (!strcmp(arguments[0], "code")) return atoi(arguments[1]);
    if (!strcmp(arguments[0], "sleep")) {
        Sleep(60000);
        return 0;
    }
    if (!strcmp(arguments[0], "echo")) {
        GetEnvironmentVariableA("CHECK_VARIABLE", text, sizeof text);
        printf("%s|%s|", arguments[1], text);
        GetCurrentDirectoryA(sizeof text, text);
        printf("%s\n", text);
        return 0;
    }
    if (!strcmp(arguments[0], "talk")) {
        snprintf(pipe, sizeof pipe, "\\\\.\\pipe\\check-%s", arguments[1]);
        if (!WaitNamedPipeA(pipe, 5000)) return 91;
        HANDLE file = CreateFileA(pipe, GENERIC_READ | GENERIC_WRITE, 0, NULL, OPEN_EXISTING, 0, NULL);
        if (file == INVALID_HANDLE_VALUE) return 92;
        if (!ReadFile(file, text, sizeof text, &size, NULL)) return 93;
        for (DWORD i = 0; i < size; i++) text[i] ^= 0x20;
        if (!WriteFile(file, text, size, &size, NULL)) return 94;
        return 0;
    }
    if (!strcmp(arguments[0], "share")) {
        snprintf(pipe, sizeof pipe, "Local\\check-%s", arguments[1]);
        HANDLE mapping = OpenFileMappingA(FILE_MAP_WRITE, FALSE, pipe);
        volatile LONG *view = MapViewOfFile(mapping, FILE_MAP_WRITE, 0, 0, 0);
        snprintf(pipe, sizeof pipe, "check-event-%s", arguments[1]);
        HANDLE event = OpenEventA(EVENT_MODIFY_STATE, FALSE, pipe);
        if (!view || !event) return 95;
        InterlockedAdd(view, 41);
        return !SetEvent(event);
    }
    return 96;
}

// Games made with the Unreal Engine bring a dbghelp.dll that asks this library for its reports.
static void check_minidump(void)
{
    BOOL(WINAPI * write)(HANDLE, DWORD, HANDLE, int, void *, void *, void *);
    write = (void *)GetProcAddress(LoadLibraryA("dbgcore.dll"), "MiniDumpWriteDump");
    CHECK(write);
    if (!write) return;
    HANDLE file = CreateFileA("report.dmp", GENERIC_READ | GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_FLAG_DELETE_ON_CLOSE, NULL);
    CHECK(write(GetCurrentProcess(), GetCurrentProcessId(), file, 0, NULL, NULL, NULL));
    char mark[4] = { 0 };
    DWORD size;
    SetFilePointer(file, 0, NULL, FILE_BEGIN);
    CHECK(ReadFile(file, mark, sizeof mark, &size, NULL) && !memcmp(mark, "MDMP", 4));
    CloseHandle(file);
}

static DWORD wait_for(HANDLE process)
{
    DWORD code = ~0u;

    CHECK(process != NULL);
    CHECK(WaitForSingleObject(process, 30000) == WAIT_OBJECT_0);
    CHECK(GetExitCodeProcess(process, &code));
    CloseHandle(process);
    return code;
}

void test_processes(void)
{
    SECURITY_ATTRIBUTES inherited = { sizeof inherited, NULL, TRUE };
    char text[1024] = "", name[64], expected[256], folder[MAX_PATH];
    HANDLE read, write;
    DWORD size, code;

    double start = milliseconds();
    CHECK(wait_for(start_self("--child code 42", NULL)) == 42);
    say("  a program starts and ends in %.0f ms", milliseconds() - start);

    CHECK(CreatePipe(&read, &write, &inherited, 0));
    SetHandleInformation(read, HANDLE_FLAG_INHERIT, 0);
    SetEnvironmentVariableA("CHECK_VARIABLE", "some value");
    HANDLE process = start_self("--child echo \"two words\"", write);
    CloseHandle(write);
    size_t length = 0;
    while (length < sizeof text - 1 && ReadFile(read, text + length, sizeof text - 1 - length, &size, NULL) && size)
        length += size;
    CHECK(GetLastError() == ERROR_BROKEN_PIPE);
    CloseHandle(read);
    CHECK(wait_for(process) == 0);
    GetCurrentDirectoryA(sizeof folder, folder);
    snprintf(expected, sizeof expected, "two words|some value|%s\r\n", folder);
    if (strcmp(text, expected)) say("  read \"%s\"", text);
    CHECK(!strcmp(text, expected));

    snprintf(name, sizeof name, "\\\\.\\pipe\\check-%lu", GetCurrentProcessId());
    HANDLE pipe = CreateNamedPipeA(name, PIPE_ACCESS_DUPLEX, PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE, 1, 4096, 4096,
                                   0, NULL);
    CHECK(pipe != INVALID_HANDLE_VALUE);
    snprintf(name, sizeof name, "--child talk %lu", GetCurrentProcessId());
    process = start_self(name, NULL);
    CHECK(ConnectNamedPipe(pipe, NULL) || GetLastError() == ERROR_PIPE_CONNECTED);
    CHECK(WriteFile(pipe, "Hello", 5, &size, NULL));
    CHECK(ReadFile(pipe, text, sizeof text, &size, NULL) && size == 5 && !memcmp(text, "hELLO", 5));
    CHECK(wait_for(process) == 0);
    CloseHandle(pipe);

    snprintf(name, sizeof name, "Local\\check-%lu", GetCurrentProcessId());
    HANDLE mapping = CreateFileMappingA(INVALID_HANDLE_VALUE, NULL, PAGE_READWRITE, 0, 4096, name);
    volatile LONG *view = MapViewOfFile(mapping, FILE_MAP_WRITE, 0, 0, 0);
    snprintf(name, sizeof name, "check-event-%lu", GetCurrentProcessId());
    HANDLE event = CreateEventA(NULL, FALSE, FALSE, name);
    CHECK(view && event);
    *view = 1;
    snprintf(name, sizeof name, "--child share %lu", GetCurrentProcessId());
    process = start_self(name, NULL);
    CHECK(WaitForSingleObject(event, 20000) == WAIT_OBJECT_0 && *view == 42);
    CHECK(wait_for(process) == 0);
    UnmapViewOfFile((void *)view);
    CloseHandle(mapping);
    CloseHandle(event);

    // A launcher ends what it started.
    HANDLE job = CreateJobObjectA(NULL, NULL);
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION limits = { 0 };
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    CHECK(SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limits, sizeof limits));
    process = start_self("--child sleep", NULL);
    CHECK(AssignProcessToJobObject(job, process));
    HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    PROCESSENTRY32 entry = { .dwSize = sizeof entry };
    BOOL is_found = FALSE;
    for (BOOL more = Process32First(snapshot, &entry); more; more = Process32Next(snapshot, &entry))
        is_found |= entry.th32ProcessID == GetProcessId(process) && entry.th32ParentProcessID == GetCurrentProcessId();
    CHECK(is_found);
    CloseHandle(snapshot);
    CloseHandle(job);
    CHECK(WaitForSingleObject(process, 10000) == WAIT_OBJECT_0);
    CloseHandle(process);
    process = start_self("--child sleep", NULL);
    CHECK(TerminateProcess(process, 77) && WaitForSingleObject(process, 10000) == WAIT_OBJECT_0);
    CHECK(GetExitCodeProcess(process, &code) && code == 77);
    CloseHandle(process);
    check_minidump();
}
