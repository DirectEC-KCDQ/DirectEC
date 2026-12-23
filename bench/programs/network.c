// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Sockets as online games and the client of Steam use them, and web requests.
#include "check.h"
#include <iphlpapi.h>
#include <mswsock.h>
#include <process.h>
#include <winhttp.h>

static const struct sockaddr_in loopback = { .sin_family = AF_INET, .sin_addr.s_net = 127, .sin_addr.s_impno = 1 };

static SOCKET listen_somewhere(struct sockaddr_in *address)
{
    SOCKET listener = WSASocketW(AF_INET, SOCK_STREAM, 0, NULL, 0, WSA_FLAG_OVERLAPPED);
    int size = sizeof *address;

    *address = loopback;
    CHECK(listener != INVALID_SOCKET);
    CHECK(!bind(listener, (struct sockaddr *)address, size));
    CHECK(!getsockname(listener, (struct sockaddr *)address, &size) && address->sin_port);
    CHECK(!listen(listener, SOMAXCONN));
    return listener;
}

static void *extension(SOCKET socket, GUID id)
{
    void *function = NULL;
    DWORD size;

    CHECK(!WSAIoctl(socket, SIO_GET_EXTENSION_FUNCTION_POINTER, &id, sizeof id, &function, sizeof function, &size,
                    NULL, NULL));
    return function;
}

// Without waiting: select, then events.
static void check_polling(void)
{
    struct sockaddr_in address;
    struct timeval limit = { 5, 0 };
    char text[64];
    fd_set writable;
    u_long on = 1, waiting = 0;
    BOOL no_delay = TRUE;
    WSANETWORKEVENTS events = { 0 };

    SOCKET listener = listen_somewhere(&address);
    SOCKET client = socket(AF_INET, SOCK_STREAM, 0);
    CHECK(!ioctlsocket(client, FIONBIO, &on));
    CHECK(connect(client, (struct sockaddr *)&address, sizeof address) == SOCKET_ERROR);
    CHECK(WSAGetLastError() == WSAEWOULDBLOCK);
    SOCKET server = accept(listener, NULL, NULL);
    CHECK(server != INVALID_SOCKET);
    FD_ZERO(&writable);
    FD_SET(client, &writable);
    CHECK(select(0, NULL, &writable, NULL, &limit) == 1 && FD_ISSET(client, &writable));
    CHECK(!setsockopt(client, IPPROTO_TCP, TCP_NODELAY, (char *)&no_delay, sizeof no_delay));
    CHECK(recv(client, text, sizeof text, 0) == SOCKET_ERROR && WSAGetLastError() == WSAEWOULDBLOCK);

    WSAEVENT event = WSACreateEvent();
    CHECK(!WSAEventSelect(client, event, FD_READ | FD_CLOSE));
    CHECK(send(server, "hello", 5, 0) == 5);
    CHECK(WSAWaitForMultipleEvents(1, &event, FALSE, 5000, FALSE) == WSA_WAIT_EVENT_0);
    CHECK(!WSAEnumNetworkEvents(client, event, &events) && events.lNetworkEvents & FD_READ);
    CHECK(!ioctlsocket(client, FIONREAD, &waiting) && waiting == 5);
    CHECK(recv(client, text, sizeof text, 0) == 5 && !memcmp(text, "hello", 5));
    closesocket(server);
    CHECK(WSAWaitForMultipleEvents(1, &event, FALSE, 5000, FALSE) == WSA_WAIT_EVENT_0);
    CHECK(!WSAEnumNetworkEvents(client, event, &events) && events.lNetworkEvents & FD_CLOSE);
    CHECK(recv(client, text, sizeof text, 0) == 0);
    WSACloseEvent(event);
    closesocket(client);
    closesocket(listener);
}

enum { ROUNDS = 5000, MESSAGE = 64 };

static unsigned __stdcall echo(void *argument)
{
    SOCKET socket = (SOCKET)argument;
    char message[MESSAGE];
    int size;

    while ((size = recv(socket, message, sizeof message, 0)) > 0) send(socket, message, size, 0);
    closesocket(socket);
    return 0;
}

// With a completion port, as servers and big engines do.
static void check_completions(void)
{
    struct sockaddr_in address, any = { .sin_family = AF_INET };
    char names[2 * (sizeof(struct sockaddr_in) + 16)], message[MESSAGE];
    WSABUF buffer = { MESSAGE, message };
    OVERLAPPED accepting = { 0 }, operation, *done;
    ULONG_PTR key;
    DWORD size, flags;

    HANDLE port = CreateIoCompletionPort(INVALID_HANDLE_VALUE, NULL, 0, 0);
    SOCKET listener = listen_somewhere(&address);
    SOCKET server = WSASocketW(AF_INET, SOCK_STREAM, 0, NULL, 0, WSA_FLAG_OVERLAPPED);
    SOCKET client = WSASocketW(AF_INET, SOCK_STREAM, 0, NULL, 0, WSA_FLAG_OVERLAPPED);
    LPFN_ACCEPTEX accept_ex = (LPFN_ACCEPTEX)extension(listener, (GUID)WSAID_ACCEPTEX);
    LPFN_CONNECTEX connect_ex = (LPFN_CONNECTEX)extension(client, (GUID)WSAID_CONNECTEX);
    CHECK(CreateIoCompletionPort((HANDLE)listener, port, 1, 0) == port);
    CHECK(CreateIoCompletionPort((HANDLE)client, port, 2, 0) == port);
    if (!accept_ex || !connect_ex) return;

    CHECK(!accept_ex(listener, server, names, 0, sizeof names / 2, sizeof names / 2, &size, &accepting));
    CHECK(WSAGetLastError() == ERROR_IO_PENDING);
    CHECK(!bind(client, (struct sockaddr *)&any, sizeof any));
    memset(&operation, 0, sizeof operation);
    CHECK(connect_ex(client, (struct sockaddr *)&address, sizeof address, NULL, 0, NULL, &operation) ||
          WSAGetLastError() == ERROR_IO_PENDING);
    unsigned seen = 0;
    for (int i = 0; i < 2; i++) {
        CHECK(GetQueuedCompletionStatus(port, &size, &key, &done, 5000));
        seen |= 1u << key;
    }
    CHECK(seen == 6);
    CHECK(!setsockopt(client, SOL_SOCKET, SO_UPDATE_CONNECT_CONTEXT, NULL, 0));
    CHECK(!setsockopt(server, SOL_SOCKET, SO_UPDATE_ACCEPT_CONTEXT, (char *)&listener, sizeof listener));

    HANDLE thread = (HANDLE)_beginthreadex(NULL, 0, echo, (void *)server, 0, NULL);
    int wrong = 0;
    double start = milliseconds();
    for (int i = 0; i < ROUNDS && !wrong; i++) {
        memset(message, i, sizeof message);
        memset(&operation, 0, sizeof operation);
        if (WSASend(client, &buffer, 1, NULL, 0, &operation, NULL) && WSAGetLastError() != WSA_IO_PENDING) wrong++;
        if (!GetQueuedCompletionStatus(port, &size, &key, &done, 5000) || size != MESSAGE) wrong++;
        memset(message, 0, sizeof message);
        for (DWORD got = 0; got < MESSAGE && !wrong; got += size) {
            WSABUF rest = { MESSAGE - got, message + got };
            flags = 0;
            memset(&operation, 0, sizeof operation);
            if (WSARecv(client, &rest, 1, NULL, &flags, &operation, NULL) && WSAGetLastError() != WSA_IO_PENDING) wrong++;
            if (!GetQueuedCompletionStatus(port, &size, &key, &done, 5000) || !size) wrong++;
        }
        for (int j = 0; j < MESSAGE; j++) wrong += message[j] != (char)i;
    }
    say("  a message and its answer: %.1f us", (milliseconds() - start) * 1000 / ROUNDS);
    CHECK(!wrong);

    // A read which nothing answers can be given up.
    flags = 0;
    memset(&operation, 0, sizeof operation);
    CHECK(WSARecv(client, &buffer, 1, NULL, &flags, &operation, NULL) == SOCKET_ERROR);
    CHECK(CancelIoEx((HANDLE)client, &operation));
    CHECK(!GetQueuedCompletionStatus(port, &size, &key, &done, 5000) && done == &operation);
    CHECK(GetLastError() == ERROR_OPERATION_ABORTED);
    closesocket(client);
    CHECK(WaitForSingleObject(thread, 5000) == WAIT_OBJECT_0);
    CloseHandle(thread);
    closesocket(listener);
    CloseHandle(port);
}

static void check_datagrams(void)
{
    struct sockaddr_in here = loopback, from;
    int size = sizeof here, buffer = 1 << 20;
    DWORD limit = 100;
    static char sent[8192], received[16384];

    SOCKET one = socket(AF_INET, SOCK_DGRAM, 0), other = socket(AF_INET, SOCK_DGRAM, 0);
    CHECK(!bind(one, (struct sockaddr *)&here, sizeof here));
    CHECK(!getsockname(one, (struct sockaddr *)&here, &size));
    CHECK(!setsockopt(one, SOL_SOCKET, SO_RCVBUF, (char *)&buffer, sizeof buffer));
    CHECK(!setsockopt(one, SOL_SOCKET, SO_RCVTIMEO, (char *)&limit, sizeof limit));
    for (int i = 0; i < (int)sizeof sent; i++) sent[i] = (char)(i * 7);
    CHECK(sendto(other, sent, sizeof sent, 0, (struct sockaddr *)&here, sizeof here) == sizeof sent);
    size = sizeof from;
    CHECK(recvfrom(one, received, sizeof received, 0, (struct sockaddr *)&from, &size) == sizeof sent);
    CHECK(!memcmp(sent, received, sizeof sent) && from.sin_addr.s_addr == htonl(INADDR_LOOPBACK));
    CHECK(sendto(other, sent, 100, 0, (struct sockaddr *)&here, sizeof here) == 100);
    CHECK(recv(one, received, 10, 0) == SOCKET_ERROR && WSAGetLastError() == WSAEMSGSIZE);
    double start = milliseconds();
    CHECK(recv(one, received, 10, 0) == SOCKET_ERROR && WSAGetLastError() == WSAETIMEDOUT);
    CHECK(milliseconds() - start > 80);
    closesocket(one);
    closesocket(other);
}

static void check_adapters(void)
{
    ULONG size = 1 << 16;
    IP_ADAPTER_ADDRESSES *list = malloc(size);
    int usable = 0;

    CHECK(!GetAdaptersAddresses(AF_INET, GAA_FLAG_INCLUDE_GATEWAYS, NULL, list, &size));
    for (IP_ADAPTER_ADDRESSES *one = list; one; one = one->Next) {
        say("  adapter %ls, type %lu, status %d, address %s", one->FriendlyName, one->IfType, one->OperStatus,
            one->FirstUnicastAddress ? "yes" : "no");
        usable += one->IfType != IF_TYPE_SOFTWARE_LOOPBACK && one->OperStatus == IfOperStatusUp && one->FirstUnicastAddress;
    }
    CHECK(usable);
    free(list);
}

void test_sockets(void)
{
    struct addrinfo hints = { .ai_family = AF_INET, .ai_socktype = SOCK_STREAM }, *found = NULL;
    WSADATA data;
    char name[256];

    CHECK(!WSAStartup(MAKEWORD(2, 2), &data) && data.wVersion == MAKEWORD(2, 2));
    check_polling();
    check_completions();
    check_datagrams();
    CHECK(!getaddrinfo("localhost", "80", &hints, &found));
    if (found) {
        const struct sockaddr_in *address = (struct sockaddr_in *)found->ai_addr;
        CHECK(address->sin_addr.s_addr == htonl(INADDR_LOOPBACK) && address->sin_port == htons(80));
        freeaddrinfo(found);
    }
    CHECK(!gethostname(name, sizeof name) && *name);
    check_adapters();
    CHECK(!WSACleanup());
}

// A server that says what it was asked for. /moved leads to /end, and /large is long.
static unsigned __stdcall serve(void *argument)
{
    SOCKET listener = (SOCKET)argument, client;

    while ((client = accept(listener, NULL, NULL)) != INVALID_SOCKET) {
        static char request[1 << 16], answer[1 << 16];
        int size = 0, got, wanted = 0;
        char *end = NULL, *length;

        while (size < (int)sizeof request - 1 && (got = recv(client, request + size, sizeof request - 1 - size, 0)) > 0) {
            size += got;
            request[size] = 0;
            end = strstr(request, "\r\n\r\n");
            length = strstr(request, "Content-Length: ");
            wanted = length ? atoi(length + 16) : 0;
            if (end && request + size - (end + 4) >= wanted) break;
        }
        if (end && !strncmp(request, "GET /moved ", 11)) {
            size = snprintf(answer, sizeof answer, "HTTP/1.1 302 Found\r\nLocation: /end\r\nContent-Length: 0\r\n"
                                                   "Connection: close\r\n\r\n");
            send(client, answer, size, 0);
        } else if (end && !strncmp(request, "GET /large ", 11)) {
            size = snprintf(answer, sizeof answer, "HTTP/1.1 200 OK\r\nContent-Length: %d\r\nConnection: close\r\n\r\n",
                            LARGE_FILE);
            send(client, answer, size, 0);
            for (int at = 0; at < LARGE_FILE; at += size) {
                for (size = 0; size < (int)sizeof answer && at + size < LARGE_FILE; size++) answer[size] = LARGE_BYTE(at + size);
                if (send(client, answer, size, 0) != size) break;
            }
        } else if (end) {
            int line = (int)strcspn(request, "\r");
            size = snprintf(answer, sizeof answer, "HTTP/1.1 200 OK\r\nContent-Length: %d\r\nX-Check: yes\r\n"
                                                   "Connection: close\r\n\r\n%.*s|%.*s",
                            line + 1 + wanted, line, request, wanted, end + 4);
            send(client, answer, size, 0);
        }
        shutdown(client, SD_SEND);
        while (recv(client, answer, sizeof answer, 0) > 0) {}
        closesocket(client);
    }
    return 0;
}

unsigned short start_server(void)
{
    struct sockaddr_in address;
    WSADATA data;

    WSAStartup(MAKEWORD(2, 2), &data);
    CloseHandle((HANDLE)_beginthreadex(NULL, 0, serve, (void *)listen_somewhere(&address), 0, NULL));
    return ntohs(address.sin_port);
}

struct answer {
    DWORD error, status, size;
    char text[512];
};

static struct answer ask(HINTERNET session, const WCHAR *host, unsigned short port, const WCHAR *verb, const WCHAR *path,
                         const char *body, DWORD flags)
{
    struct answer answer = { 0 };
    DWORD size = sizeof answer.status, length = body ? (DWORD)strlen(body) : 0, got;
    HINTERNET server = WinHttpConnect(session, host, port, 0);
    HINTERNET request = WinHttpOpenRequest(server, verb, path, NULL, NULL, NULL, flags);

    if (!WinHttpSendRequest(request, NULL, 0, (void *)body, length, length, 0) || !WinHttpReceiveResponse(request, NULL)) {
        answer.error = GetLastError();
    } else {
        WinHttpQueryHeaders(request, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, NULL, &answer.status, &size, NULL);
        size = sizeof answer.size;
        WinHttpQueryHeaders(request, WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER, NULL, &answer.size, &size, NULL);
        for (length = 0; WinHttpReadData(request, answer.text + length, sizeof answer.text - 1 - length, &got) && got;) length += got;
    }
    WinHttpCloseHandle(request);
    WinHttpCloseHandle(server);
    return answer;
}

void test_web(void)
{
    // What DirectEC downloads the client of Steam from.
    static const WCHAR host[] = L"cdn.cloudflare.steamstatic.com", path[] = L"/client/installer/SteamSetup.exe";
    unsigned short port = start_server();
    struct answer answer;

    HINTERNET session = WinHttpOpen(L"DirectEC check", WINHTTP_ACCESS_TYPE_NO_PROXY, NULL, NULL, 0);
    CHECK(session != NULL);
    answer = ask(session, L"127.0.0.1", port, L"GET", L"/hello?a=1", NULL, 0);
    CHECK(!answer.error && answer.status == 200 && !strcmp(answer.text, "GET /hello?a=1 HTTP/1.1|"));
    answer = ask(session, L"127.0.0.1", port, L"POST", L"/form", "some=thing", 0);
    CHECK(!answer.error && answer.status == 200 && !strcmp(answer.text, "POST /form HTTP/1.1|some=thing"));
    answer = ask(session, L"127.0.0.1", port, L"GET", L"/moved", NULL, 0);
    CHECK(!answer.error && answer.status == 200 && !strcmp(answer.text, "GET /end HTTP/1.1|"));

    // The world outside may fail once.
    for (int i = 0; i < 3; i++) {
        answer = ask(session, host, INTERNET_DEFAULT_HTTPS_PORT, L"HEAD", path, NULL, WINHTTP_FLAG_SECURE);
        if (!answer.error) break;
        Sleep(1000);
    }
    say("  https: error %lu, status %lu, %lu bytes", answer.error, answer.status, answer.size);
    CHECK(!answer.error && answer.status == 200 && answer.size > 1000000);

    // The certificate is for the name, not for the address.
    struct addrinfo hints = { .ai_family = AF_INET }, *found = NULL;
    CHECK(!getaddrinfo("cdn.cloudflare.steamstatic.com", NULL, &hints, &found));
    if (found) {
        WCHAR address[INET_ADDRSTRLEN];
        InetNtopW(AF_INET, &((struct sockaddr_in *)found->ai_addr)->sin_addr, address, COUNT(address));
        answer = ask(session, address, INTERNET_DEFAULT_HTTPS_PORT, L"HEAD", path, NULL, WINHTTP_FLAG_SECURE);
        say("  a wrong certificate: error %lu", answer.error);
        CHECK(answer.error);
        freeaddrinfo(found);
    }
    WinHttpCloseHandle(session);
}
