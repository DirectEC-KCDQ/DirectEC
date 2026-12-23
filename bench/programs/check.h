// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Tests written as ordinary Windows programs: what they expect is what Windows does.
#pragma once
#define COBJMACROS
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// One line of output, written at once: several processes share it.
void say(const char *format, ...) __attribute__((format(printf, 1, 2)));
// A failed check is told, and the test goes on.
void failed(const char *file, int line, const char *what);
// An order to the bench, see `Bench::obey`. FALSE when the program runs without it.
BOOL order(const char *format, ...) __attribute__((format(printf, 1, 2)));
double milliseconds(void);
// Starts this program again. The caller closes the handle.
HANDLE start_self(const char *arguments, HANDLE output);

#define CHECK(condition) ((condition) ? (void)0 : failed(__FILE__, __LINE__, #condition))
#define GOOD(result) CHECK(SUCCEEDED(result))
#define COUNT(array) (sizeof(array) / sizeof *(array))
#if defined(__i386__) || defined(__x86_64__)
#define HAS_X86 1
#else
#define HAS_X86 0
#endif

// DXVK and VKD3D-Proton exist for the programs of PCs only.
#if defined(__aarch64__) && !defined(__arm64ec__)
#define DIRECT3D_TESTS(X)
#else
#define DIRECT3D_TESTS(X) \
    X(direct3d9) \
    X(direct3d11) \
    X(direct3d12) \
    X(screen9) \
    X(screen11) \
    X(screen12)
#endif

#define TESTS(X) \
    X(system) \
    X(language) \
    X(files) \
    X(replacing) \
    X(changes) \
    X(registry) \
    X(clock) \
    X(threads) \
    X(waits) \
    X(memory) \
    X(blocks) \
    X(faults) \
    X(numbers) \
    X(ordering) \
    X(processes) \
    X(sockets) \
    X(web) \
    X(downloads) \
    X(crypto) \
    X(folders) \
    X(fonts) \
    X(pictures) \
    X(window) \
    X(clipboard) \
    X(gamepad) \
    X(modules) \
    DIRECT3D_TESTS(X)

#define DECLARE(name) void test_##name(void);
TESTS(DECLARE)
#undef DECLARE

// The other side of `test_processes`, in another process.
int child_main(int count, char **arguments);

// The panel of the bench.
#define PANEL_WIDTH 1280
#define PANEL_HEIGHT 720
// A window with four colors, and what the panel shows of it: see window.c.
HWND open_window(DWORD style, int x, int y, int width, int height);
void live(int duration);
unsigned char *take_picture(const char *name);
int color_at(const unsigned char *picture, int x, int y);
void check_four_colors(const char *name, int x, int y, int width, int height);

// A web server of this process, see `serve`: returns its port.
unsigned short start_server(void);
#define LARGE_FILE 5000000
#define LARGE_BYTE(at) ((unsigned char)((at) * 31 + ((at) >> 12)))
