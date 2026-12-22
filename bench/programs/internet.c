// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// The older ways to download, which installers and launchers still use.
#include "check.h"
#include <urlmon.h>
#include <wininet.h>

static int wrong_bytes(const WCHAR *path)
{
    static unsigned char bytes[LARGE_FILE + 1];
    HANDLE file = CreateFileW(path, GENERIC_READ, 0, NULL, OPEN_EXISTING, 0, NULL);
    DWORD size = 0;
    int wrong = 0;

    CHECK(ReadFile(file, bytes, sizeof bytes, &size, NULL));
    CloseHandle(file);
    CHECK(size == LARGE_FILE);
    for (DWORD i = 0; i < size; i++) wrong += bytes[i] != LARGE_BYTE(i);
    return wrong;
}

void test_downloads(void)
{
    static char part[10000];
    unsigned short port = start_server();
    WCHAR url[64], path[MAX_PATH];
    char text[64] = "";
    DWORD size, status = 0, total = 0;

    swprintf(url, COUNT(url), L"http://127.0.0.1:%u/large", port);
    HINTERNET session = InternetOpenW(L"DirectEC check", INTERNET_OPEN_TYPE_DIRECT, NULL, NULL, 0);
    CHECK(session != NULL);
    double start = milliseconds();
    HINTERNET request = InternetOpenUrlW(session, url, NULL, 0, INTERNET_FLAG_RELOAD | INTERNET_FLAG_NO_CACHE_WRITE, 0);
    CHECK(request != NULL);
    size = sizeof status;
    CHECK(HttpQueryInfoW(request, HTTP_QUERY_STATUS_CODE | HTTP_QUERY_FLAG_NUMBER, &status, &size, NULL) && status == 200);
    int wrong = 0;
    while (InternetReadFile(request, part, sizeof part, &size) && size) {
        for (DWORD i = 0; i < size; i++) wrong += (unsigned char)part[i] != LARGE_BYTE(total + i);
        total += size;
    }
    say("  %.0f MB/s", total / 1000.0 / (milliseconds() - start));
    CHECK(total == LARGE_FILE && !wrong);
    InternetCloseHandle(request);

    HINTERNET server = InternetConnectW(session, L"127.0.0.1", port, NULL, NULL, INTERNET_SERVICE_HTTP, 0, 0);
    request = HttpOpenRequestW(server, L"POST", L"/form", NULL, NULL, NULL, INTERNET_FLAG_RELOAD, 0);
    CHECK(HttpSendRequestW(request, L"Content-Type: text/plain\r\n", -1, "a body", 6));
    CHECK(InternetReadFile(request, text, sizeof text - 1, &size));
    CHECK(!strcmp(text, "POST /form HTTP/1.1|a body"));
    InternetCloseHandle(request);
    InternetCloseHandle(server);
    InternetCloseHandle(session);

    CHECK(GetTempPathW(COUNT(path), path) && GetTempFileNameW(path, L"get", 0, path));
    CHECK(URLDownloadToFileW(NULL, url, path, 0, NULL) == S_OK);
    CHECK(!wrong_bytes(path));
    CHECK(DeleteFileW(path));
}
