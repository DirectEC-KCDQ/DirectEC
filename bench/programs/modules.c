// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// The Windows modules a player adds: a game must get them instead of those of Wine.
#include "check.h"
#include <objbase.h>

// Wine writes this after the DOS header of its own libraries.
#define MARK 0x40
static const char wine[] = "Wine ";

static BOOL is_from_wine(const char *path)
{
    char start[MARK + sizeof wine - 1] = { 0 };
    DWORD size = 0;
    HANDLE file = CreateFileA(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL);

    CHECK(file != INVALID_HANDLE_VALUE);
    ReadFile(file, start, sizeof start, &size, NULL);
    CloseHandle(file);
    return !memcmp(start + MARK, wine, sizeof wine - 1);
}

// A shader, compiled by the library of Microsoft.
static void compile(void)
{
    typedef HRESULT (WINAPI *compile_t)(const void *, SIZE_T, const char *, const void *, void *,
        const char *, const char *, UINT, UINT, IUnknown **, IUnknown **);
    static const char source[] = "float4 main(float4 p : POSITION) : SV_Position { return p * 2; }";
    HMODULE library = GetModuleHandleA("d3dcompiler_43.dll");
    IUnknown *code = NULL, *errors = NULL;

    if (!library) return;
    compile_t function = (compile_t)(void *)GetProcAddress(library, "D3DCompile");
    CHECK(function != NULL);
    if (!function) return;
    GOOD(function(source, sizeof source - 1, NULL, NULL, NULL, "main", "vs_4_0", 0, 0, &code, &errors));
    CHECK(code != NULL);
    if (code) IUnknown_Release(code);
    if (errors) IUnknown_Release(errors);
    say("  D3DCompile answers");
}

static void create(const char *library, const char *name, const char *text)
{
    WCHAR wide[40];
    CLSID class;
    IUnknown *object = NULL;

    if (!GetModuleHandleA(library)) return;
    MultiByteToWideChar(CP_ACP, 0, text, -1, wide, COUNT(wide));
    GOOD(CLSIDFromString(wide, &class));
    HRESULT result = CoCreateInstance(&class, NULL, CLSCTX_INPROC_SERVER, &IID_IUnknown, (void **)&object);
    say("  %s: %#lx", name, result);
    GOOD(result);
    if (object) IUnknown_Release(object);
}

static char loading[MAX_PATH];
static volatile LONG turn;

// A library that shows a message, or waits for something, would block a game.
static DWORD WINAPI watch(void *argument)
{
    for (LONG before = turn;; before = turn) {
        Sleep(15000);
        if (turn != before) continue;
        say("  %s: does not finish loading", loading);
        CHECK(!"a library of Microsoft loads");
        order("picture modules");
        Sleep(2000);
        TerminateProcess(GetCurrentProcess(), 1);
    }
    return 0;
}

// As a game built with Visual C++ 2005 or 2008, whose manifest names what it needs.
static void load_assembly(const char *folder)
{
    char arch[16], name[64], token[32], version[32], temporary[MAX_PATH], path[2 * MAX_PATH], text[1024];
    ULONG_PTR cookie;
    DWORD size;
    WIN32_FIND_DATAA found;
    int loaded = 0;

    if (sscanf(folder, "%15[^_]_%63[^_]_%31[^_]_%31[^_]_", arch, name, token, version) != 4) return;
    if (strcmp(arch, sizeof(void *) == 8 ? "amd64" : "x86")) return;
    snprintf(text, sizeof text,
        "<assembly xmlns=\"urn:schemas-microsoft-com:asm.v1\" manifestVersion=\"1.0\"><dependency><dependentAssembly>"
        "<assemblyIdentity type=\"win32\" name=\"%s\" version=\"%.4s1.0\" processorArchitecture=\"%s\" publicKeyToken=\"%s\"/>"
        "</dependentAssembly></dependency></assembly>", name, version, arch, token);
    GetTempPathA(sizeof temporary, temporary);
    snprintf(path, sizeof path, "%s\\check.manifest", temporary);
    HANDLE file = CreateFileA(path, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, 0, NULL);
    CHECK(WriteFile(file, text, strlen(text), &size, NULL));
    CloseHandle(file);
    ACTCTXA description = { .cbSize = sizeof description, .lpSource = path };
    HANDLE context = CreateActCtxA(&description);
    CHECK(context != INVALID_HANDLE_VALUE);
    DeleteFileA(path);
    if (context == INVALID_HANDLE_VALUE) return;
    CHECK(ActivateActCtx(context, &cookie));
    GetWindowsDirectoryA(temporary, sizeof temporary);
    snprintf(path, sizeof path, "%s\\winsxs\\%s\\*.dll", temporary, folder);
    HANDLE search = FindFirstFileA(path, &found);
    CHECK(search != INVALID_HANDLE_VALUE);
    do {
        strcpy(loading, found.cFileName);
        InterlockedIncrement(&turn);
        HMODULE library = LoadLibraryA(found.cFileName);
        if (!library) say("  %s: error %lu", found.cFileName, GetLastError());
        CHECK(library != NULL);
        GetModuleFileNameA(library, path, sizeof path);
        if (!strstr(path, folder)) say("  %s comes from %s", found.cFileName, path);
        CHECK(strstr(path, folder) != NULL);
        loaded++;
    } while (FindNextFileA(search, &found));
    FindClose(search);
    DeactivateActCtx(0, cookie);
    say("  %s: %d libraries", name, loaded);
}

static void load_assemblies(void)
{
    char path[MAX_PATH];
    WIN32_FIND_DATAA found;

    GetWindowsDirectoryA(path, sizeof path);
    strcat(path, "\\winsxs\\manifests\\*_directec.manifest");
    HANDLE search = FindFirstFileA(path, &found);
    if (search == INVALID_HANDLE_VALUE) return;
    do {
        *strrchr(found.cFileName, '.') = 0;
        load_assembly(found.cFileName);
    } while (FindNextFileA(search, &found));
    FindClose(search);
}

void test_modules(void)
{
    char folder[MAX_PATH], path[2 * MAX_PATH];
    WIN32_FIND_DATAA found;
    int loaded = 0;

    CloseHandle(CreateThread(NULL, 0, watch, NULL, 0, NULL));
    GetSystemDirectoryA(folder, sizeof folder);
    snprintf(path, sizeof path, "%s\\*.dll", folder);
    HANDLE search = FindFirstFileA(path, &found);
    CHECK(search != INVALID_HANDLE_VALUE);
    if (search == INVALID_HANDLE_VALUE) return;
    do {
        snprintf(path, sizeof path, "%s\\%s", folder, found.cFileName);
        if (is_from_wine(path)) continue;
        strcpy(loading, found.cFileName);
        InterlockedIncrement(&turn);
        SetLastError(0);
        HMODULE library = LoadLibraryA(found.cFileName);
        if (!library) {
            say("  %s: error %lu", found.cFileName, GetLastError());
            CHECK(!"a library of Microsoft loads");
            continue;
        }
        loaded++;
        if (!memcmp((const char *)library + MARK, wine, sizeof wine - 1)) {
            say("  %s: the one of Wine", found.cFileName);
            CHECK(!"a library of Microsoft comes first");
        }
    } while (FindNextFileA(search, &found));
    FindClose(search);
    say("  %d libraries that are not of Wine", loaded);
    load_assemblies();
    compile();
    GOOD(CoInitializeEx(NULL, COINIT_MULTITHREADED));
    create("xaudio2_7.dll", "XAudio 2.7", "{5a508685-a254-4fba-9b82-9a24b00306af}");
    create("xactengine2_10.dll", "XACT 2.10", "{65d822a4-4799-42c6-9b18-d26cf66dd320}");
    create("xactengine3_7.dll", "XACT 3.7", "{bcc782bc-6492-4c22-8c35-f5d72fe73c6e}");
    CoUninitialize();
}
