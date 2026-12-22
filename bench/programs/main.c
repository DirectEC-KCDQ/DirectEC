// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// check.exe             runs every test, each one in its own process
// check.exe <test>...   runs these tests in this process
#include "check.h"
#include <stdarg.h>

static const struct {
    const char *name;
    void (*run)(void);
} tests[] = {
#define ENTRY(name) { #name, test_##name },
    TESTS(ENTRY)
#undef ENTRY
};

static LONG failures;

static void write_line(char *line, int length, int size)
{
    DWORD written;

    if (length > size - 2) length = size - 2;
    line[length++] = '\n';
    WriteFile(GetStdHandle(STD_OUTPUT_HANDLE), line, length, &written, NULL);
}

void say(const char *format, ...)
{
    char line[1024];
    va_list arguments;

    va_start(arguments, format);
    int length = vsnprintf(line, sizeof line, format, arguments);
    va_end(arguments);
    write_line(line, length, sizeof line);
}

void failed(const char *file, int line, const char *what)
{
    DWORD error = GetLastError();
    const char *name = strrchr(file, '/');

    InterlockedIncrement(&failures);
    say("  FAILED %s:%d: %s (last error %lu)", name ? name + 1 : file, line, what, error);
}

BOOL order(const char *format, ...)
{
    static LONG number;
    char line[256];
    va_list arguments;

    if (!GetEnvironmentVariableA("DIRECTEC_BENCH", line, sizeof line)) return FALSE;
    // The log folds the lines that repeat: each order has a number of its own.
    int length = snprintf(line, sizeof line, "@%lu.%ld ", GetCurrentProcessId(), InterlockedIncrement(&number));
    va_start(arguments, format);
    length += vsnprintf(line + length, sizeof line - length, format, arguments);
    va_end(arguments);
    write_line(line, length, sizeof line);
    return TRUE;
}

double milliseconds(void)
{
    LARGE_INTEGER now, frequency;

    QueryPerformanceFrequency(&frequency);
    QueryPerformanceCounter(&now);
    return now.QuadPart * 1000.0 / frequency.QuadPart;
}

HANDLE start_self(const char *arguments, HANDLE output)
{
    char path[MAX_PATH], line[2 * MAX_PATH];
    STARTUPINFOA startup = { .cb = sizeof startup, .dwFlags = STARTF_USESTDHANDLES };
    PROCESS_INFORMATION process;

    startup.hStdInput = GetStdHandle(STD_INPUT_HANDLE);
    startup.hStdOutput = output ? output : GetStdHandle(STD_OUTPUT_HANDLE);
    startup.hStdError = GetStdHandle(STD_ERROR_HANDLE);
    GetModuleFileNameA(NULL, path, sizeof path);
    snprintf(line, sizeof line, "\"%s\" %s", path, arguments);
    if (!CreateProcessA(NULL, line, NULL, NULL, TRUE, 0, NULL, NULL, &startup, &process)) return NULL;
    CloseHandle(process.hThread);
    return process.hProcess;
}

static int run(const char *name)
{
    for (size_t i = 0; i < COUNT(tests); i++) {
        if (strcmp(tests[i].name, name)) continue;
        failures = 0;
        tests[i].run();
        return failures != 0;
    }
    say("no test is named %s", name);
    return 2;
}

int main(int count, char **arguments)
{
    int result = 0;

    if (count > 1 && !strcmp(arguments[1], "--child")) return child_main(count - 2, arguments + 2);
    if (count > 1) {
        for (int i = 1; i < count; i++) result |= run(arguments[i]);
        return result;
    }
    for (size_t i = 0; i < COUNT(tests); i++) {
        const char *name = tests[i].name;
        double start = milliseconds();
        HANDLE process = start_self(name, NULL);
        DWORD code = ~0u;

        if (!process) {
            say("FAIL %s: not started, error %lu", name, GetLastError());
            result++;
            continue;
        }
        if (WaitForSingleObject(process, 90000) == WAIT_TIMEOUT) {
            say("FAIL %s: does not end", name);
            TerminateProcess(process, 3);
            result++;
        } else {
            GetExitCodeProcess(process, &code);
            if (code) result++;
            if (code > 9) say("FAIL %s: code %#lx", name, code);
            else say("%s %s in %.0f ms", code ? "FAIL" : "PASS", name, milliseconds() - start);
        }
        CloseHandle(process);
    }
    say("%d of %d tests failed", result, (int)COUNT(tests));
    return result;
}
