// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// The files of a game: next to its program, where they are read, and in the Windows disk.
#include "check.h"

static void fill(unsigned char *bytes, size_t size)
{
    unsigned value = 1;

    for (size_t i = 0; i < size; i++) bytes[i] = (value = value * 1103515245 + 12345) >> 16;
}

static void check_folder(const char *root)
{
    enum { SIZE = 8 << 20 };
    static unsigned char written[SIZE], read[SIZE];
    char folder[MAX_PATH], path[MAX_PATH], other[MAX_PATH];
    WIN32_FIND_DATAA found;
    WIN32_FIND_DATAW wide;
    ULARGE_INTEGER available;
    DWORD size;

    snprintf(folder, sizeof folder, "%sCheck %lu", root, GetCurrentProcessId());
    CHECK(CreateDirectoryA(folder, NULL));
    CHECK(!CreateDirectoryA(folder, NULL) && GetLastError() == ERROR_ALREADY_EXISTS);
    snprintf(path, sizeof path, "%s\\Data File.BIN", folder);
    fill(written, SIZE);

    double start = milliseconds();
    HANDLE file = CreateFileA(path, GENERIC_READ | GENERIC_WRITE, 0, NULL, CREATE_NEW, 0, NULL);
    CHECK(file != INVALID_HANDLE_VALUE);
    CHECK(WriteFile(file, written, SIZE, &size, NULL) && size == SIZE);
    // Nobody else may open it.
    CHECK(CreateFileA(path, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_EXISTING, 0, NULL) ==
              INVALID_HANDLE_VALUE && GetLastError() == ERROR_SHARING_VIOLATION);
    CHECK(CloseHandle(file));

    // Games do not care about the case of the names.
    snprintf(other, sizeof other, "%s\\DATA file.bin", folder);
    CharUpperBuffA(other + 3, 5);
    file = CreateFileA(other, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, FILE_FLAG_SEQUENTIAL_SCAN, NULL);
    CHECK(file != INVALID_HANDLE_VALUE);
    CHECK(GetFileSize(file, NULL) == SIZE);
    CHECK(ReadFile(file, read, SIZE, &size, NULL) && size == SIZE && !memcmp(read, written, SIZE));
    CHECK(ReadFile(file, read, 16, &size, NULL) && size == 0);
    CHECK(SetFilePointer(file, 4097, NULL, FILE_BEGIN) == 4097);
    CHECK(ReadFile(file, read, 100, &size, NULL) && size == 100 && !memcmp(read, written + 4097, 100));
    CloseHandle(file);
    say("  %s: 8 MB written and read in %.1f ms", root, milliseconds() - start);

    // Asynchronous reads, as those of the engines that stream their worlds.
    file = CreateFileA(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, NULL);
    HANDLE port = CreateIoCompletionPort(file, NULL, 42, 0);
    OVERLAPPED reads[8] = { 0 }, *done;
    ULONG_PTR key;
    CHECK(port != NULL);
    memset(read, 0, SIZE);
    for (int i = 0; i < 8; i++) {
        reads[i].Offset = i << 20;
        CHECK(ReadFile(file, read + (i << 20), 1 << 20, NULL, &reads[i]) || GetLastError() == ERROR_IO_PENDING);
    }
    for (int i = 0; i < 8; i++)
        CHECK(GetQueuedCompletionStatus(port, &size, &key, &done, 5000) && size == 1 << 20 && key == 42);
    CHECK(!memcmp(read, written, SIZE));
    CloseHandle(port);

    HANDLE mapping = CreateFileMappingA(file, NULL, PAGE_READONLY, 0, 0, NULL);
    unsigned char *view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 65536, 65536);
    CHECK(view && !memcmp(view, written + 65536, 65536));
    CHECK(UnmapViewOfFile(view));
    CloseHandle(mapping);
    CloseHandle(file);

    file = CreateFileA(path, GENERIC_READ | GENERIC_WRITE, 0, NULL, OPEN_EXISTING, 0, NULL);
    mapping = CreateFileMappingA(file, NULL, PAGE_READWRITE, 0, 0, NULL);
    view = MapViewOfFile(mapping, FILE_MAP_WRITE, 0, 0, 0);
    CHECK(view != NULL);
    if (view) memcpy(view + 10, "mapped", 6);
    CHECK(FlushViewOfFile(view, 0));
    UnmapViewOfFile(view);
    CloseHandle(mapping);
    SetFilePointer(file, 10, NULL, FILE_BEGIN);
    CHECK(ReadFile(file, read, 6, &size, NULL) && !memcmp(read, "mapped", 6));
    FILETIME date = { 0, 0x01d00000 }, last;
    CHECK(SetFileTime(file, NULL, NULL, &date) && GetFileTime(file, NULL, NULL, &last));
    CHECK(!CompareFileTime(&date, &last));
    CHECK(SetFilePointer(file, 1000, NULL, FILE_BEGIN) == 1000 && SetEndOfFile(file) && GetFileSize(file, NULL) == 1000);
    CloseHandle(file);

    snprintf(other, sizeof other, "%s\\renamed.dat", folder);
    CHECK(MoveFileExA(path, other, MOVEFILE_REPLACE_EXISTING));
    CHECK(GetFileAttributesA(path) == INVALID_FILE_ATTRIBUTES && GetLastError() == ERROR_FILE_NOT_FOUND);
    CHECK(CopyFileA(other, path, TRUE));
    CHECK(SetFileAttributesA(path, FILE_ATTRIBUTE_READONLY));
    CHECK(!DeleteFileA(path) && GetLastError() == ERROR_ACCESS_DENIED);
    CHECK(SetFileAttributesA(path, FILE_ATTRIBUTE_NORMAL));
    HANDLE accents = CreateFileW(L"check-\u00e9\u00e0\u0153\u65e5.txt", GENERIC_WRITE, 0, NULL, CREATE_ALWAYS,
                                 FILE_FLAG_DELETE_ON_CLOSE, NULL);
    CHECK(accents != INVALID_HANDLE_VALUE);
    HANDLE search = FindFirstFileW(L"CHECK-\u00c9*.txt", &wide);
    CHECK(search != INVALID_HANDLE_VALUE && !wcscmp(wide.cFileName, L"check-\u00e9\u00e0\u0153\u65e5.txt"));
    FindClose(search);
    CloseHandle(accents);
    CHECK(GetFileAttributesW(L"check-\u00e9\u00e0\u0153\u65e5.txt") == INVALID_FILE_ATTRIBUTES);

    int names = 0;
    snprintf(path, sizeof path, "%s\\*", folder);
    search = FindFirstFileA(path, &found);
    CHECK(search != INVALID_HANDLE_VALUE);
    do names++;
    while (FindNextFileA(search, &found));
    CHECK(GetLastError() == ERROR_NO_MORE_FILES && names == 4);
    FindClose(search);
    snprintf(path, sizeof path, "%s\\data*.b?n", folder);
    search = FindFirstFileA(path, &found);
    CHECK(search != INVALID_HANDLE_VALUE && found.nFileSizeLow == 1000 && !strcmp(found.cFileName, "Data File.BIN"));
    FindClose(search);

    CHECK(!RemoveDirectoryA(folder) && GetLastError() == ERROR_DIR_NOT_EMPTY);
    CHECK(DeleteFileA(other));
    snprintf(path, sizeof path, "%s\\Data File.BIN", folder);
    CHECK(DeleteFileA(path));
    CHECK(RemoveDirectoryA(folder));
    CHECK(GetDiskFreeSpaceExA(root, &available, NULL, NULL) && available.QuadPart > 1 << 20);
}

void test_files(void)
{
    char temporary[MAX_PATH], folder[MAX_PATH];

    GetTempPathA(sizeof temporary, temporary);
    check_folder(temporary);
    // Where the program is: drive G: on the phone.
    GetModuleFileNameA(NULL, folder, sizeof folder);
    strrchr(folder, '\\')[1] = 0;
    check_folder(folder);
}

static BOOL starts_with(const char *path, const char *text)
{
    char read[16] = "";
    DWORD size;
    HANDLE file = CreateFileA(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL);

    if (file == INVALID_HANDLE_VALUE) return FALSE;
    ReadFile(file, read, strlen(text), &size, NULL);
    CloseHandle(file);
    return !strcmp(read, text);
}

// Installers replace files of Windows, that every game shares until then. The bench checks
// that those of Wine did not change.
void test_replacing(void)
{
    static const char path[] = "C:\\windows\\system32\\avicap32.dll", other[] = "C:\\windows\\system32\\avifil32.dll";
    char kept[MAX_PATH];
    DWORD size;

    if (!GetProcAddress(GetModuleHandleA("ntdll.dll"), "wine_get_version")) {
        say("  Windows protects its own files");
        return;
    }
    GetTempPathA(sizeof kept, kept);
    snprintf(kept + strlen(kept), 32, "kept-%lu.dll", GetCurrentProcessId());
    CHECK(CopyFileA(path, kept, TRUE));
    HANDLE file = CreateFileA(path, GENERIC_WRITE, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL);
    CHECK(file != INVALID_HANDLE_VALUE);
    size = GetFileSize(file, NULL);
    CHECK(size > 4096);
    CHECK(WriteFile(file, "changed", 7, &size, NULL) && size == 7);
    CloseHandle(file);
    CHECK(starts_with(path, "changed"));
    CHECK(DeleteFileA(path));
    CHECK(GetFileAttributesA(path) == INVALID_FILE_ATTRIBUTES && GetLastError() == ERROR_FILE_NOT_FOUND);
    CHECK(MoveFileExA(kept, path, MOVEFILE_COPY_ALLOWED));
    CHECK(starts_with(path, "MZ"));
    HMODULE module = LoadLibraryA("avicap32.dll");
    CHECK(module != NULL);
    FreeLibrary(module);

    CHECK(CopyFileA(other, kept, TRUE));
    CHECK(SetFileAttributesA(other, FILE_ATTRIBUTE_READONLY));
    CHECK(GetFileAttributesA(other) & FILE_ATTRIBUTE_READONLY);
    CHECK(SetFileAttributesA(other, FILE_ATTRIBUTE_NORMAL));
    file = CreateFileA(other, GENERIC_WRITE, 0, NULL, TRUNCATE_EXISTING, 0, NULL);
    CHECK(file != INVALID_HANDLE_VALUE && GetFileSize(file, NULL) == 0);
    CloseHandle(file);
    CHECK(MoveFileExA(kept, other, MOVEFILE_COPY_ALLOWED | MOVEFILE_REPLACE_EXISTING));
    CHECK(starts_with(other, "MZ"));
}

void test_changes(void)
{
    char folder[MAX_PATH], path[MAX_PATH];
    DWORD buffer[1024], size = 0;
    OVERLAPPED overlapped = { .hEvent = CreateEventA(NULL, TRUE, FALSE, NULL) };

    GetTempPathA(sizeof path, path);
    snprintf(folder, sizeof folder, "%schanges-%lu", path, GetCurrentProcessId());
    CHECK(CreateDirectoryA(folder, NULL));
    HANDLE directory = CreateFileA(folder, FILE_LIST_DIRECTORY, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                                   NULL, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED, NULL);
    CHECK(directory != INVALID_HANDLE_VALUE);
    CHECK(ReadDirectoryChangesW(directory, buffer, sizeof buffer, FALSE, FILE_NOTIFY_CHANGE_FILE_NAME, NULL,
                                &overlapped, NULL));
    snprintf(path, sizeof path, "%s\\new.txt", folder);
    HANDLE file = CreateFileA(path, GENERIC_WRITE, 0, NULL, CREATE_NEW, 0, NULL);
    CHECK(file != INVALID_HANDLE_VALUE);
    CloseHandle(file);
    CHECK(WaitForSingleObject(overlapped.hEvent, 5000) == WAIT_OBJECT_0);
    CHECK(GetOverlappedResult(directory, &overlapped, &size, FALSE) && size);
    FILE_NOTIFY_INFORMATION *change = (FILE_NOTIFY_INFORMATION *)buffer;
    CHECK(change->Action == FILE_ACTION_ADDED && change->FileNameLength == 14 && !memcmp(change->FileName, L"new.txt", 14));
    CloseHandle(directory);
    CloseHandle(overlapped.hEvent);
    CHECK(DeleteFileA(path));
    CHECK(RemoveDirectoryA(folder));
}
