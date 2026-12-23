// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#pragma once
#define COBJMACROS
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void say(const char *format, ...) __attribute__((format(printf, 1, 2)));
void failed(const char *file, int line, const char *what);
BOOL order(const char *format, ...) __attribute__((format(printf, 1, 2)));
double milliseconds(void);
HANDLE start_self(const char *arguments, HANDLE output);

#define CHECK(condition) ((condition) ? (void)0 : failed(__FILE__, __LINE__, #condition))
#define GOOD(result) CHECK(SUCCEEDED(result))
#define COUNT(array) (sizeof(array) / sizeof *(array))
#if defined(__i386__) || defined(__x86_64__)
#define HAS_X86 1
#else
#define HAS_X86 0
#endif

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

int child_main(int count, char **arguments);

#define PANEL_WIDTH 1280
#define PANEL_HEIGHT 720
HWND open_window(DWORD style, int x, int y, int width, int height);
void live(int duration);
unsigned char *take_picture(const char *name);
int color_at(const unsigned char *picture, int x, int y);
void check_four_colors(const char *name, int x, int y, int width, int height);

unsigned short start_server(void);
#define LARGE_FILE 5000000
#define LARGE_BYTE(at) ((unsigned char)((at) * 31 + ((at) >> 12)))
