// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// The window of a game, what the player sees of it, and what the player does. The bench
// plays the player and takes the pictures: without it, only the window is checked.
#include "check.h"
#define DIRECTINPUT_VERSION 0x0800
#include <dinput.h>

enum { RED = 0xff0000, GREEN = 0x00ff00, BLUE = 0x0000ff, WHITE = 0xffffff };

// What the window received.
static struct {
    int downs[256], ups[256], repeats, moves, wheel, buttons, raw_x, raw_y, raw_keys, timers, activations;
    WCHAR text[32];
    int length;
    POINT mouse;
} seen;

static LRESULT CALLBACK procedure(HWND window, UINT message, WPARAM first, LPARAM second)
{
    switch (message) {
    case WM_PAINT: {
        // Four colors, to know which way is up.
        static const COLORREF colors[] = { RGB(255, 0, 0), RGB(0, 255, 0), RGB(0, 0, 255), RGB(255, 255, 255) };
        PAINTSTRUCT paint;
        RECT area;
        HDC dc = BeginPaint(window, &paint);
        GetClientRect(window, &area);
        for (int i = 0; i < 4; i++) {
            RECT part = { i % 2 * area.right / 2, i / 2 * area.bottom / 2, (i % 2 + 1) * area.right / 2,
                          (i / 2 + 1) * area.bottom / 2 };
            HBRUSH brush = CreateSolidBrush(colors[i]);
            FillRect(dc, &part, brush);
            DeleteObject(brush);
        }
        EndPaint(window, &paint);
        return 0;
    }
    case WM_ACTIVATE: seen.activations += LOWORD(first) != WA_INACTIVE; break;
    case WM_KEYDOWN:
    case WM_SYSKEYDOWN:
        if (second & 1 << 30) seen.repeats++;
        else seen.downs[first & 255]++;
        break;
    case WM_KEYUP:
    case WM_SYSKEYUP: seen.ups[first & 255]++; break;
    case WM_CHAR:
        if (seen.length < (int)COUNT(seen.text) - 1) seen.text[seen.length++] = (WCHAR)first;
        break;
    case WM_MOUSEMOVE:
        seen.moves++;
        seen.mouse = (POINT){ (short)LOWORD(second), (short)HIWORD(second) };
        break;
    case WM_LBUTTONDOWN: seen.buttons |= 1; break;
    case WM_RBUTTONDOWN: seen.buttons |= 2; break;
    case WM_MBUTTONDOWN: seen.buttons |= 4; break;
    case WM_XBUTTONDOWN: seen.buttons |= HIWORD(first) << 3; break;
    case WM_MOUSEWHEEL: seen.wheel += GET_WHEEL_DELTA_WPARAM(first); break;
    case WM_TIMER: seen.timers++; break;
    case WM_INPUT: {
        RAWINPUT input;
        UINT size = sizeof input;
        if (GetRawInputData((HRAWINPUT)second, RID_INPUT, &input, &size, sizeof input.header) == ~0u) break;
        if (input.header.dwType == RIM_TYPEMOUSE && !(input.data.mouse.usFlags & MOUSE_MOVE_ABSOLUTE)) {
            seen.raw_x += input.data.mouse.lLastX;
            seen.raw_y += input.data.mouse.lLastY;
        } else if (input.header.dwType == RIM_TYPEKEYBOARD) {
            seen.raw_keys++;
        }
        break;
    }
    }
    return DefWindowProcW(window, message, first, second);
}

// Handles messages for a while, as the loop of a game.
void live(int duration)
{
    double end = milliseconds() + duration;
    double left = duration;
    MSG message;

    do {
        if (duration) MsgWaitForMultipleObjects(0, NULL, FALSE, (DWORD)left + 1, QS_ALLINPUT);
        while (PeekMessageW(&message, NULL, 0, 0, PM_REMOVE)) {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        left = end - milliseconds();
    } while (left > 0);
}

// What the player does takes a moment to arrive.
#define WAIT(condition)                                                         \
    do {                                                                        \
        for (int turns = 0; turns < 100 && !(condition); turns++) live(20);     \
        CHECK(condition);                                                       \
    } while (0)

// The panel shows every window in its middle, wherever the program has put it.
static POINT on_panel(HWND window, int x, int y)
{
    RECT area;
    POINT origin = { 0, 0 };

    GetWindowRect(window, &area);
    ClientToScreen(window, &origin);
    return (POINT){ (PANEL_WIDTH - (area.right - area.left)) / 2 + origin.x - area.left + x,
                    (PANEL_HEIGHT - (area.bottom - area.top)) / 2 + origin.y - area.top + y };
}

HWND open_window(DWORD style, int x, int y, int width, int height)
{
    static const WCHAR name[] = L"DirectEC check";
    WNDCLASSW class = { .style = CS_HREDRAW | CS_VREDRAW, .lpfnWndProc = procedure, .lpszClassName = name,
                        .hInstance = GetModuleHandleW(NULL), .hCursor = LoadCursorW(NULL, (WCHAR *)IDC_ARROW) };

    RegisterClassW(&class);
    HWND window = CreateWindowExW(0, name, L"\u00c9cran de contr\u00f4le", style | WS_VISIBLE, x, y, width, height, NULL, NULL,
                                  class.hInstance, NULL);
    CHECK(window != NULL);
    SetForegroundWindow(window);
    live(300);
    return window;
}

// What the panel shows, taken by the bench. The caller frees the pixels.
unsigned char *take_picture(const char *name)
{
    enum { SIZE = PANEL_WIDTH * PANEL_HEIGHT * 3, HEADER = 16 };
    char path[MAX_PATH];
    unsigned char *bytes = malloc(HEADER + SIZE);

    snprintf(path, sizeof path, "Z:\\sdcard\\pictures\\%s-%lu.ppm", name, GetCurrentProcessId());
    if (!order("picture %s-%lu", name, GetCurrentProcessId())) return NULL;
    for (int i = 0; i < 100; i++) {
        WIN32_FILE_ATTRIBUTE_DATA data;
        live(50);
        if (GetFileAttributesExA(path, GetFileExInfoStandard, &data) && data.nFileSizeLow == HEADER + SIZE) break;
    }
    FILE *file = fopen(path, "rb");
    size_t size = file ? fread(bytes, 1, HEADER + SIZE, file) : 0;
    if (file) fclose(file);
    CHECK(size == HEADER + SIZE && !memcmp(bytes, "P6\n1280 720\n255\n", HEADER));
    memmove(bytes, bytes + HEADER, SIZE);
    return bytes;
}

int color_at(const unsigned char *picture, int x, int y)
{
    const unsigned char *pixel = picture + 3 * (y * PANEL_WIDTH + x);
    return pixel[0] << 16 | pixel[1] << 8 | pixel[2];
}

static void press(int code, int key)
{
    int downs = seen.downs[key], ups = seen.ups[key];

    order("key %d 1", code);
    order("key %d 0", code);
    WAIT(seen.ups[key] > ups);
    if (seen.downs[key] != downs + 1) say("  position %d is not key %#x", code, key);
    CHECK(seen.downs[key] == downs + 1 && seen.ups[key] == ups + 1);
}

static void check_keyboard(void)
{
    // Positions of the keys, as Linux numbers them: A, Q, 2 and E of a French keyboard.
    memset(&seen, 0, sizeof seen);
    press(16, 'A');
    press(30, 'Q');
    press(3, '2');
    press(18, 'E');
    CHECK(!wcscmp(seen.text, L"aq\u00e9e"));
    memset(&seen, 0, sizeof seen);
    order("key 42 1");
    WAIT(seen.downs[VK_SHIFT]);
    press(16, 'A');
    press(3, '2');
    order("key 42 0");
    WAIT(seen.ups[VK_SHIFT]);
    CHECK(!wcscmp(seen.text, L"A2") && seen.downs[VK_SHIFT] == 1 && seen.ups[VK_SHIFT] == 1);
    // Alt Gr is Control and Alt together.
    memset(&seen, 0, sizeof seen);
    order("key 100 1");
    WAIT(seen.downs[VK_MENU] && seen.downs[VK_CONTROL]);
    press(11, '0');
    order("key 100 0");
    WAIT(seen.ups[VK_MENU] && seen.ups[VK_CONTROL]);
    CHECK(!wcscmp(seen.text, L"@"));

    static const struct {
        int code, key;
    } others[] = { { 103, VK_UP }, { 108, VK_DOWN }, { 105, VK_LEFT }, { 106, VK_RIGHT }, { 1, VK_ESCAPE },
                   { 28, VK_RETURN }, { 57, VK_SPACE }, { 29, VK_CONTROL }, { 63, VK_F5 }, { 15, VK_TAB },
                   { 14, VK_BACK }, { 58, VK_CAPITAL }, { 58, VK_CAPITAL } };
    for (size_t i = 0; i < COUNT(others); i++) press(others[i].code, others[i].key);

    // Held, as to walk.
    memset(&seen, 0, sizeof seen);
    order("key 17 1");
    WAIT(seen.downs['Z']);
    live(1000);
    CHECK(GetAsyncKeyState('Z') < 0 && GetKeyState('Z') < 0);
    order("key 17 0");
    WAIT(seen.ups['Z']);
    say("  a key held one second repeats %d times", seen.repeats);
    CHECK(seen.downs['Z'] == 1 && seen.ups['Z'] == 1 && seen.repeats > 5 && !(GetAsyncKeyState('Z') & 0x8000));
}

static BOOL is_mouse_at(HWND window, int x, int y)
{
    POINT cursor;

    return GetCursorPos(&cursor) && ScreenToClient(window, &cursor) && cursor.x == x && cursor.y == y && seen.mouse.x == x &&
           seen.mouse.y == y;
}

static void check_mouse(HWND window)
{
    static const POINT places[] = { { 100, 100 }, { 110, 120 }, { 0, 0 }, { 639, 479 } };

    memset(&seen, 0, sizeof seen);
    for (size_t i = 0; i < COUNT(places); i++) {
        POINT place = on_panel(window, places[i].x, places[i].y);
        order("motion %ld %ld", place.x, place.y);
        WAIT(is_mouse_at(window, places[i].x, places[i].y));
    }
    for (int button = 272; button <= 276; button++) {
        order("button %d 1", button);
        WAIT(seen.buttons == (2 << (button - 272)) - 1);
        order("button %d 0", button);
    }
    order("scroll 1");
    WAIT(seen.wheel == 120);
    order("scroll -2");
    WAIT(seen.wheel == -120);
}

static BOOL is_down(IDirectInputDevice8W *keyboard, int key)
{
    BYTE keys[256] = { 0 };
    return SUCCEEDED(IDirectInputDevice8_GetDeviceState(keyboard, sizeof keys, keys)) && keys[key] & 0x80;
}

// First person games hide the cursor, keep it in the window, and want only movements.
static void check_raw_input(HWND window)
{
    RAWINPUTDEVICE devices[] = { { 1, 2, 0, window }, { 1, 6, 0, window } };
    RECT area;
    POINT middle, cursor;

    CHECK(RegisterRawInputDevices(devices, COUNT(devices), sizeof *devices));
    GetWindowRect(window, &area);
    middle = (POINT){ (area.left + area.right) / 2, (area.top + area.bottom) / 2 };
    ShowCursor(FALSE);
    SetCursor(NULL);
    CHECK(ClipCursor(&area));
    CHECK(SetCursorPos(middle.x, middle.y));
    live(200);
    CHECK(GetCursorPos(&cursor) && cursor.x == middle.x && cursor.y == middle.y);
    memset(&seen, 0, sizeof seen);
    // Far more than the size of the window: a player turns around.
    for (int i = 0; i < 1000; i++) order("delta 7 -3");
    WAIT(seen.raw_x == 7000 && seen.raw_y == -3000);
    if (seen.raw_x != 7000) say("  1000 movements of 7, -3 make %d, %d", seen.raw_x, seen.raw_y);
    CHECK(GetCursorPos(&cursor) && PtInRect(&area, cursor));
    press(30, 'Q');
    CHECK(seen.raw_keys == 2);
    // The way most games turn: the cursor goes back to the middle after each image.
    CHECK(SetCursorPos(middle.x, middle.y));
    live(200);
    int x = 0, y = 0;
    for (int i = 0; i < 100; i++) {
        order("delta 5 2");
        live(10);
        GetCursorPos(&cursor);
        x += cursor.x - middle.x;
        y += cursor.y - middle.y;
        SetCursorPos(middle.x, middle.y);
    }
    live(300);
    GetCursorPos(&cursor);
    x += cursor.x - middle.x;
    y += cursor.y - middle.y;
    say("  100 movements of 5, 2 with the cursor put back make %d, %d", x, y);
    CHECK(x == 500 && y == 200);

    IDirectInput8W *input = NULL;
    IDirectInputDevice8W *keyboard = NULL, *mouse = NULL;
    DIMOUSESTATE state = { 0 };
    CHECK(SUCCEEDED(DirectInput8Create(GetModuleHandleW(NULL), DIRECTINPUT_VERSION, &IID_IDirectInput8W, (void **)&input, NULL)));
    CHECK(SUCCEEDED(IDirectInput8_CreateDevice(input, &GUID_SysKeyboard, &keyboard, NULL)));
    CHECK(SUCCEEDED(IDirectInput8_CreateDevice(input, &GUID_SysMouse, &mouse, NULL)));
    IDirectInputDevice8_SetDataFormat(keyboard, &c_dfDIKeyboard);
    IDirectInputDevice8_SetDataFormat(mouse, &c_dfDIMouse);
    IDirectInputDevice8_SetCooperativeLevel(keyboard, window, DISCL_FOREGROUND | DISCL_NONEXCLUSIVE);
    IDirectInputDevice8_SetCooperativeLevel(mouse, window, DISCL_FOREGROUND | DISCL_EXCLUSIVE);
    CHECK(SUCCEEDED(IDirectInputDevice8_Acquire(keyboard)) && SUCCEEDED(IDirectInputDevice8_Acquire(mouse)));
    IDirectInputDevice8_GetDeviceState(mouse, sizeof state, &state);
    order("delta 5 9");
    order("button 272 1");
    order("key 17 1");
    WAIT(is_down(keyboard, DIK_W));
    CHECK(SUCCEEDED(IDirectInputDevice8_GetDeviceState(mouse, sizeof state, &state)));
    CHECK(state.lX == 5 && state.lY == 9 && state.rgbButtons[0] & 0x80);
    order("button 272 0");
    order("key 17 0");
    WAIT(!is_down(keyboard, DIK_W));
    IDirectInputDevice8_Unacquire(mouse);
    IDirectInputDevice8_Unacquire(keyboard);
    IDirectInputDevice8_Release(mouse);
    IDirectInputDevice8_Release(keyboard);
    IDirectInput8_Release(input);
    ClipCursor(NULL);
    ShowCursor(TRUE);
}

// The window fills this part of the panel, and nothing else is there.
void check_four_colors(const char *name, int x, int y, int width, int height)
{
    enum { EDGE = 3 };
    static const int colors[] = { RED, GREEN, BLUE, WHITE };
    unsigned char *picture = take_picture(name);

    for (int i = 0; picture && i < 4; i++) {
        BOOL right = i % 2, low = i / 2;
        const POINT inside[] = { { x + (right ? width - 1 : 0), y + (low ? height - 1 : 0) },
                                 { x + width / 2 + (right ? EDGE : -EDGE), y + height / 2 + (low ? EDGE : -EDGE) } };
        for (int j = 0; j < 2; j++) {
            int color = color_at(picture, inside[j].x, inside[j].y);
            if (color != colors[i]) say("  %s: %06x at %ld, %ld", name, color, inside[j].x, inside[j].y);
            CHECK(color == colors[i]);
        }
    }
    const POINT outside[] = { { x - 1, y + height / 2 }, { x + width, y + height / 2 }, { x + width / 2, y - 1 },
                              { x + width / 2, y + height } };
    for (int i = 0; picture && i < 4; i++) {
        if (outside[i].x < 0 || outside[i].x >= PANEL_WIDTH || outside[i].y < 0 || outside[i].y >= PANEL_HEIGHT) continue;
        int color = color_at(picture, outside[i].x, outside[i].y);
        CHECK(color != colors[0] && color != colors[1] && color != colors[2]);
    }
    free(picture);
}

static void check_modes(HWND window)
{
    DEVMODEW mode = { .dmSize = sizeof mode }, now = { .dmSize = sizeof now };
    int modes = 0, common = 0;
    POINT cursor;

    CHECK(EnumDisplaySettingsW(NULL, ENUM_CURRENT_SETTINGS, &now));
    for (int i = 0; EnumDisplaySettingsW(NULL, i, &mode); i++) {
        modes++;
        common |= (mode.dmPelsWidth == 640 && mode.dmPelsHeight == 480) | (mode.dmPelsWidth == 800 && mode.dmPelsHeight == 600) << 1 |
                  (mode.dmPelsWidth == now.dmPelsWidth && mode.dmPelsHeight == now.dmPelsHeight) << 2;
    }
    say("  screen %lux%lu at %lu Hz, %d modes", now.dmPelsWidth, now.dmPelsHeight, now.dmDisplayFrequency, modes);
    CHECK(common == 7);
    if (!GetEnvironmentVariableA("DIRECTEC_BENCH", NULL, 0)) return;

    CHECK(now.dmPelsWidth == PANEL_WIDTH && now.dmPelsHeight == PANEL_HEIGHT);
    SetWindowPos(window, HWND_TOP, 0, 0, PANEL_WIDTH, PANEL_HEIGHT, SWP_FRAMECHANGED);
    live(300);
    check_four_colors("full", 0, 0, PANEL_WIDTH, PANEL_HEIGHT);
    // An older game changes the size of the screen, which must keep its proportions.
    mode = (DEVMODEW){ .dmSize = sizeof mode, .dmFields = DM_PELSWIDTH | DM_PELSHEIGHT, .dmPelsWidth = 800, .dmPelsHeight = 600 };
    CHECK(ChangeDisplaySettingsExW(NULL, &mode, NULL, CDS_FULLSCREEN, NULL) == DISP_CHANGE_SUCCESSFUL);
    SetWindowPos(window, HWND_TOP, 0, 0, 800, 600, SWP_FRAMECHANGED);
    live(500);
    CHECK(GetSystemMetrics(SM_CXSCREEN) == 800 && GetSystemMetrics(SM_CYSCREEN) == 600);
    check_four_colors("mode", (PANEL_WIDTH - 960) / 2, 0, 960, PANEL_HEIGHT);
    // A quarter of the image from its left and top edges.
    order("motion %d %d", (PANEL_WIDTH - 960) / 2 + 240, PANEL_HEIGHT / 4);
    WAIT(GetCursorPos(&cursor) && cursor.x == 200 && cursor.y == 150);
    CHECK(ChangeDisplaySettingsExW(NULL, NULL, NULL, 0, NULL) == DISP_CHANGE_SUCCESSFUL);
    live(300);
    CHECK(GetSystemMetrics(SM_CXSCREEN) == PANEL_WIDTH);
}

void test_window(void)
{
    static const WCHAR copied[] = L"copi\u00e9";
    BOOL is_played = GetEnvironmentVariableA("DIRECTEC_BENCH", NULL, 0) != 0;
    WCHAR title[64];
    RECT area;

    HWND window = open_window(WS_POPUP, 200, 100, 640, 480);
    CHECK(GetWindowTextW(window, title, COUNT(title)) && !wcscmp(title, L"\u00c9cran de contr\u00f4le"));
    CHECK(FindWindowW(NULL, title) == window);
    CHECK(GetWindowRect(window, &area) && area.left == 200 && area.top == 100 && area.right == 840 && area.bottom == 580);
    CHECK(SetTimer(window, 1, 20, NULL));
    live(500);
    KillTimer(window, 1);
    CHECK(seen.timers > 10 && seen.timers < 30);
    if (is_played) {
        CHECK(GetForegroundWindow() == window && GetFocus() == window);
        POINT corner = on_panel(window, 0, 0);
        check_four_colors("window", corner.x, corner.y, 640, 480);
        check_keyboard();
        check_mouse(window);
        check_raw_input(window);
        HGLOBAL memory = GlobalAlloc(GMEM_MOVEABLE, sizeof copied);
        memcpy(GlobalLock(memory), copied, sizeof copied);
        GlobalUnlock(memory);
        CHECK(OpenClipboard(window) && EmptyClipboard() && SetClipboardData(CF_UNICODETEXT, memory) && CloseClipboard());
        CHECK(OpenClipboard(window) && (memory = GetClipboardData(CF_UNICODETEXT)) != NULL);
        CHECK(memory && !wcscmp(GlobalLock(memory), copied));
        CloseClipboard();
    }
    check_modes(window);
    CHECK(DestroyWindow(window));

    // A window with a frame, as launchers have.
    window = open_window(WS_OVERLAPPEDWINDOW, 100, 60, 800, 500);
    if (is_played) {
        RECT client;
        POINT corner = on_panel(window, 0, 0);
        GetClientRect(window, &client);
        CHECK(client.right > 700 && client.bottom > 400);
        check_four_colors("frame", corner.x, corner.y, client.right, client.bottom);
        ShowWindow(window, SW_MINIMIZE);
        live(200);
        CHECK(IsIconic(window));
        ShowWindow(window, SW_RESTORE);
        live(300);
        CHECK(!IsIconic(window));
        check_four_colors("again", corner.x, corner.y, client.right, client.bottom);
    }
    DestroyWindow(window);
}

static BOOL clipboard_is(const WCHAR *expected)
{
    BOOL result = FALSE;

    if (!OpenClipboard(NULL)) return FALSE;
    HANDLE data = GetClipboardData(CF_UNICODETEXT);
    const WCHAR *text = data ? GlobalLock(data) : NULL;
    if (text) {
        result = !lstrcmpW(text, expected);
        GlobalUnlock(data);
    }
    CloseClipboard();
    return result;
}

// Texts go to the phone and come back, see `Command::Phone` of the bench.
void test_clipboard(void)
{
    static const WCHAR copied[] = L"\u00c9p\u00e9e de Windows";
    HWND window = open_window(WS_OVERLAPPEDWINDOW, 100, 100, 400, 300);
    HANDLE data = GlobalAlloc(GMEM_MOVEABLE, sizeof copied);
    BOOL has_phone = order("phone");

    if (has_phone) WAIT(clipboard_is(L"\u00c9p\u00e9e du t\u00e9l\u00e9phone"));
    memcpy(GlobalLock(data), copied, sizeof copied);
    GlobalUnlock(data);
    CHECK(OpenClipboard(window));
    CHECK(EmptyClipboard());
    CHECK(SetClipboardData(CF_UNICODETEXT, data) != NULL);
    CHECK(CloseClipboard());
    // The bench adds a word to what it receives, and copies that.
    if (has_phone) WAIT(clipboard_is(L"\u00c9p\u00e9e de Windows, lu"));
    else CHECK(clipboard_is(copied));
    DestroyWindow(window);
}
