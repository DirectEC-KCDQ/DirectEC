// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// What Windows says about itself, its language, its clock, its registry and its folders.
#include "check.h"
#include <knownfolders.h>
#include <lmcons.h>
#include <mmsystem.h>
#include <shlobj.h>
#if HAS_X86
#include <cpuid.h>
#endif

typedef LONG(WINAPI *GetVersion_t)(OSVERSIONINFOW *);

void test_system(void)
{
    SYSTEM_INFO info;
    MEMORYSTATUSEX memory = { .dwLength = sizeof memory };
    OSVERSIONINFOW version = { .dwOSVersionInfoSize = sizeof version };
    BOOL is_wow64 = FALSE;
    char name[256];
    DWORD size = sizeof name;

    GetSystemInfo(&info);
    say("  %lu processors of architecture %u", info.dwNumberOfProcessors, info.wProcessorArchitecture);
    CHECK(info.dwPageSize == 4096);
    CHECK(info.dwAllocationGranularity == 65536);
    CHECK(info.dwNumberOfProcessors >= 1);
#if defined(__i386__)
    CHECK(info.wProcessorArchitecture == PROCESSOR_ARCHITECTURE_INTEL);
#elif defined(__x86_64__)
    CHECK(info.wProcessorArchitecture == PROCESSOR_ARCHITECTURE_AMD64);
#endif
    CHECK(IsWow64Process(GetCurrentProcess(), &is_wow64));
    CHECK(is_wow64 == (sizeof(void *) == 4));

    CHECK(GlobalMemoryStatusEx(&memory));
    say("  memory %llu MB, %llu MB free, addresses up to %#llx", memory.ullTotalPhys >> 20,
        memory.ullAvailPhys >> 20, memory.ullTotalVirtual);
    CHECK(memory.ullTotalPhys > 1ull << 30);
    CHECK(memory.ullAvailPhys && memory.ullAvailPhys <= memory.ullTotalPhys);
#if defined(__i386__)
    // The program says that it uses addresses above 2 GB.
    CHECK(memory.ullTotalVirtual > 0xf0000000ull);
#endif

    GetVersion_t version_of = (GetVersion_t)(void *)GetProcAddress(GetModuleHandleA("ntdll.dll"), "RtlGetVersion");
    CHECK(version_of && !version_of(&version));
    say("  Windows %lu.%lu.%lu", version.dwMajorVersion, version.dwMinorVersion, version.dwBuildNumber);
    CHECK(version.dwMajorVersion >= 10);
    CHECK(GetComputerNameA(name, &size) && size > 0);
    size = sizeof name;
    CHECK(GetUserNameA(name, &size) && size > 1);

#if HAS_X86
    unsigned registers[12] = { 0 }, a, b, c, d;
    char brand[49] = "";
    __cpuid(0x80000000, a, b, c, d);
    if (a >= 0x80000004)
        for (int i = 0; i < 3; i++)
            __cpuid(0x80000002 + i, registers[4 * i], registers[4 * i + 1], registers[4 * i + 2], registers[4 * i + 3]);
    memcpy(brand, registers, 48);
    __cpuid(1, a, b, c, d);
    say("  processor \"%s\" cpuid %#x %#x %#x", brand, a, c, d);
    CHECK(d & bit_SSE2);
    CHECK(c & bit_SSE4_2);
    CHECK(c & bit_POPCNT);
    CHECK(IsProcessorFeaturePresent(PF_XMMI64_INSTRUCTIONS_AVAILABLE));
    CHECK(IsProcessorFeaturePresent(PF_COMPARE_EXCHANGE128) || sizeof(void *) == 4);
#endif
}

void test_language(void)
{
    WCHAR name[LOCALE_NAME_MAX_LENGTH], text[64];
    LARGE_INTEGER unused;

    CHECK(GetUserDefaultLocaleName(name, COUNT(name)));
    say("  language %ls, code page %u, console %u", name, GetACP(), GetOEMCP());
    CHECK(!wcscmp(name, L"fr-FR"));
    CHECK(GetACP() == 1252);
    CHECK(GetUserDefaultLangID() == 0x040c);
    CHECK(PRIMARYLANGID(GetUserDefaultUILanguage()) == LANG_FRENCH);
    CHECK(GetLocaleInfoEx(NULL, LOCALE_SDECIMAL, text, COUNT(text)) && !wcscmp(text, L","));
    CHECK(GetLocaleInfoEx(NULL, LOCALE_SDAYNAME1, text, COUNT(text)) && !wcscmp(text, L"lundi"));
    CHECK(CompareStringEx(L"fr-FR", NORM_IGNORECASE | NORM_IGNORENONSPACE, L"\u00c9t\u00e9", -1, L"ete", -1, NULL,
                          NULL, 0) == CSTR_EQUAL);
    CHECK(MultiByteToWideChar(CP_ACP, 0, "\xe9\x80", 2, text, 2) == 2 && text[0] == 0xe9 && text[1] == 0x20ac);
    CHECK(MultiByteToWideChar(CP_UTF8, 0, "\xc5\x93", 2, text, 2) == 1 && text[0] == 0x153);
    CHECK(QueryPerformanceCounter(&unused));
}

void test_clock(void)
{
    TIME_ZONE_INFORMATION zone;
    SYSTEMTIME local, universal;
    FILETIME before, after;
    TIMECAPS period;

    double start = milliseconds();
    ULONGLONG ticks = GetTickCount64();
    DWORD multimedia = timeGetTime();
    GetSystemTimeAsFileTime(&before);
    Sleep(500);
    double elapsed = milliseconds() - start;
    ULONGLONG tick_time = GetTickCount64() - ticks;
    DWORD multimedia_time = timeGetTime() - multimedia;
    GetSystemTimeAsFileTime(&after);
    double system_time = (((ULARGE_INTEGER){ { after.dwLowDateTime, after.dwHighDateTime } }).QuadPart -
                          ((ULARGE_INTEGER){ { before.dwLowDateTime, before.dwHighDateTime } }).QuadPart) / 10000.0;
    say("  500 ms: %.2f by the counter, %llu by the ticks, %lu for multimedia, %.2f by the date", elapsed, tick_time,
        multimedia_time, system_time);
    CHECK(elapsed > 495 && elapsed < 700);
    CHECK(tick_time + 32 > elapsed && tick_time < elapsed + 32);
    CHECK(multimedia_time + 32 > elapsed && multimedia_time < elapsed + 32);
    CHECK(system_time + 32 > elapsed && system_time < elapsed + 32);

    // Games ask for this, then sleep one millisecond between their frames.
    CHECK(timeGetDevCaps(&period, sizeof period) == TIMERR_NOERROR && period.wPeriodMin == 1);
    CHECK(timeBeginPeriod(1) == TIMERR_NOERROR);
    start = milliseconds();
    for (int i = 0; i < 100; i++) Sleep(1);
    elapsed = milliseconds() - start;
    timeEndPeriod(1);
    say("  Sleep(1) lasts %.3f ms", elapsed / 100);
    CHECK(elapsed >= 95 && elapsed < 300);

    GetSystemTime(&universal);
    GetLocalTime(&local);
    CHECK(GetTimeZoneInformation(&zone) != TIME_ZONE_ID_INVALID);
    say("  %04u-%02u-%02u %02u:%02u, zone %ls %ld", local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute,
        zone.StandardName, zone.Bias);
    CHECK(universal.wYear >= 2026);
}

void test_registry(void)
{
    static const WCHAR path[] = L"Software\\DirectEC\\Check";
    HKEY key, machine;
    DWORD value = 0x12345678, read = 0, size = sizeof read, type = 0, count = 0;
    WCHAR text[64];

    CHECK(!RegCreateKeyExW(HKEY_CURRENT_USER, path, 0, NULL, 0, KEY_ALL_ACCESS, NULL, &key, NULL));
    CHECK(!RegSetValueExW(key, L"Number", 0, REG_DWORD, (BYTE *)&value, sizeof value));
    CHECK(!RegQueryValueExW(key, L"NUMBER", NULL, &type, (BYTE *)&read, &size));
    CHECK(type == REG_DWORD && read == value);
    CHECK(!RegSetValueExW(key, L"T\u00e9xte", 0, REG_SZ, (BYTE *)L"\u00e9\u00e0", 6));
    size = sizeof text;
    CHECK(!RegQueryValueExW(key, L"T\u00e9xte", NULL, &type, (BYTE *)text, &size));
    CHECK(type == REG_SZ && size == 6 && !wcscmp(text, L"\u00e9\u00e0"));
    size = 2;
    CHECK(RegQueryValueExW(key, L"T\u00e9xte", NULL, &type, (BYTE *)text, &size) == ERROR_MORE_DATA && size == 6);
    CHECK(!RegQueryInfoKeyW(key, NULL, NULL, NULL, NULL, NULL, NULL, &count, NULL, NULL, NULL, NULL) && count == 2);
    CHECK(!RegDeleteValueW(key, L"Number"));
    CHECK(RegQueryValueExW(key, L"Number", NULL, NULL, NULL, NULL) == ERROR_FILE_NOT_FOUND);
    CHECK(!RegCloseKey(key));
    CHECK(!RegDeleteKeyW(HKEY_CURRENT_USER, path));

    // Read by many installers and games.
    CHECK(!RegOpenKeyExW(HKEY_LOCAL_MACHINE, L"Software\\Microsoft\\Windows NT\\CurrentVersion", 0,
                         KEY_READ | KEY_WOW64_64KEY, &machine));
    size = sizeof text;
    CHECK(!RegQueryValueExW(machine, L"ProductName", NULL, &type, (BYTE *)text, &size) && type == REG_SZ);
    say("  %ls", text);
    RegCloseKey(machine);
}

void test_folders(void)
{
    static const struct {
        const char *name;
        const KNOWNFOLDERID *id;
    } folders[] = {
        { "documents", &FOLDERID_Documents },       { "saved games", &FOLDERID_SavedGames },
        { "roaming", &FOLDERID_RoamingAppData },    { "local", &FOLDERID_LocalAppData },
        { "common", &FOLDERID_ProgramData },        { "desktop", &FOLDERID_Desktop },
        { "programs", &FOLDERID_ProgramFiles },     { "public", &FOLDERID_PublicDocuments },
    };
    WCHAR temporary[MAX_PATH], system[MAX_PATH];

    CHECK(SUCCEEDED(CoInitializeEx(NULL, COINIT_APARTMENTTHREADED)));
    for (size_t i = 0; i < COUNT(folders); i++) {
        WCHAR *path = NULL;
        HRESULT result = SHGetKnownFolderPath(folders[i].id, 0, NULL, &path);
        say("  %-12s %ls", folders[i].name, path ? path : L"?");
        CHECK(SUCCEEDED(result));
        CHECK(path && GetFileAttributesW(path) != INVALID_FILE_ATTRIBUTES);
        CoTaskMemFree(path);
    }
    CHECK(GetTempPathW(COUNT(temporary), temporary) && GetFileAttributesW(temporary) != INVALID_FILE_ATTRIBUTES);
    CHECK(GetSystemDirectoryW(system, COUNT(system)) && !_wcsicmp(system, L"C:\\windows\\system32"));

    // A shortcut, as every installer makes.
    IShellLinkW *link;
    IPersistFile *file;
    WCHAR target[MAX_PATH] = L"", name[MAX_PATH];
    swprintf(name, COUNT(name), L"%lscheck-%lu.lnk", temporary, GetCurrentProcessId());
    CHECK(SUCCEEDED(CoCreateInstance(&CLSID_ShellLink, NULL, CLSCTX_INPROC_SERVER, &IID_IShellLinkW, (void **)&link)));
    CHECK(SUCCEEDED(IShellLinkW_SetPath(link, L"C:\\windows\\system32\\notepad.exe")));
    CHECK(SUCCEEDED(IShellLinkW_QueryInterface(link, &IID_IPersistFile, (void **)&file)));
    CHECK(SUCCEEDED(IPersistFile_Save(file, name, TRUE)));
    CHECK(SUCCEEDED(IPersistFile_Load(file, name, STGM_READ)));
    CHECK(SUCCEEDED(IShellLinkW_GetPath(link, target, COUNT(target), NULL, 0)));
    CHECK(!_wcsicmp(target, L"C:\\windows\\system32\\notepad.exe"));
    IPersistFile_Release(file);
    IShellLinkW_Release(link);
    CHECK(DeleteFileW(name));
    CoUninitialize();
}
