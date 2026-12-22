// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// A controller, by each of the interfaces that games use. The bench plugs it in.
#include "check.h"
#define DIRECTINPUT_VERSION 0x0800
#include <dinput.h>
#include <xinput.h>

// Buttons of the bench, in the order of SDL.
enum { A = 1 << 0, X = 1 << 2, START = 1 << 6, LEFT_SHOULDER = 1 << 9, UP = 1 << 11 };

typedef DWORD(WINAPI *XInputGetState_t)(DWORD, XINPUT_STATE *);
typedef DWORD(WINAPI *XInputSetState_t)(DWORD, XINPUT_VIBRATION *);
typedef DWORD(WINAPI *XInputGetCapabilities_t)(DWORD, DWORD, XINPUT_CAPABILITIES *);

static BOOL is_connected(XInputGetState_t get_state, BOOL wanted)
{
    XINPUT_STATE state;

    for (int i = 0; i < 100; i++) {
        if ((get_state(0, &state) == ERROR_SUCCESS) == wanted) return TRUE;
        Sleep(50);
    }
    return FALSE;
}

static BOOL CALLBACK found_device(const DIDEVICEINSTANCEW *device, void *result)
{
    say("  DirectInput: %ls, type %#lx", device->tszProductName, device->dwDevType & 0xffff);
    *(GUID *)result = device->guidInstance;
    return DIENUM_CONTINUE;
}

static void check_direct_input(void)
{
    IDirectInput8W *input = NULL;
    IDirectInputDevice8W *device = NULL;
    GUID id = { 0 };
    DIJOYSTATE2 state = { 0 };
    DIDEVCAPS caps = { .dwSize = sizeof caps };
    DIPROPRANGE range = { { sizeof range, sizeof range.diph, 0, DIPH_DEVICE }, -1000, 1000 };

    CHECK(SUCCEEDED(DirectInput8Create(GetModuleHandleW(NULL), DIRECTINPUT_VERSION, &IID_IDirectInput8W, (void **)&input, NULL)));
    CHECK(SUCCEEDED(IDirectInput8_EnumDevices(input, DI8DEVCLASS_GAMECTRL, found_device, &id, DIEDFL_ATTACHEDONLY)));
    CHECK(SUCCEEDED(IDirectInput8_CreateDevice(input, &id, &device, NULL)));
    if (!device) return;
    CHECK(SUCCEEDED(IDirectInputDevice8_SetDataFormat(device, &c_dfDIJoystick2)));
    CHECK(SUCCEEDED(IDirectInputDevice8_SetCooperativeLevel(device, GetDesktopWindow(), DISCL_BACKGROUND | DISCL_NONEXCLUSIVE)));
    CHECK(SUCCEEDED(IDirectInputDevice8_GetCapabilities(device, &caps)));
    say("  %lu axes, %lu buttons, %lu hats", caps.dwAxes, caps.dwButtons, caps.dwPOVs);
    CHECK(caps.dwAxes >= 5 && caps.dwButtons >= 10 && caps.dwPOVs == 1);
    CHECK(SUCCEEDED(IDirectInputDevice8_SetProperty(device, DIPROP_RANGE, &range.diph)));
    CHECK(SUCCEEDED(IDirectInputDevice8_Acquire(device)));
    order("pad 0 %d 32767 0 0 0 0 0", A | UP);
    Sleep(200);
    IDirectInputDevice8_Poll(device);
    CHECK(SUCCEEDED(IDirectInputDevice8_GetDeviceState(device, sizeof state, &state)));
    say("  x %ld, y %ld, button %d, hat %ld", state.lX, state.lY, state.rgbButtons[0], (long)state.rgdwPOV[0]);
    CHECK(state.lX == 1000 && abs(state.lY) < 20 && state.rgbButtons[0] & 0x80 && state.rgdwPOV[0] == 0);
    IDirectInputDevice8_Unacquire(device);
    IDirectInputDevice8_Release(device);
    IDirectInput8_Release(input);
}

// Games that know XInput leave aside the devices whose path has IG_.
static void check_raw_devices(void)
{
    RAWINPUTDEVICELIST list[64];
    UINT count = COUNT(list);
    int pads = 0;

    count = GetRawInputDeviceList(list, &count, sizeof *list);
    CHECK(count != ~0u);
    for (UINT i = 0; count != ~0u && i < count; i++) {
        char name[512] = "";
        RID_DEVICE_INFO info = { .cbSize = sizeof info };
        UINT size = sizeof name;
        if (list[i].dwType != RIM_TYPEHID) continue;
        GetRawInputDeviceInfoA(list[i].hDevice, RIDI_DEVICENAME, name, &size);
        size = sizeof info;
        GetRawInputDeviceInfoA(list[i].hDevice, RIDI_DEVICEINFO, &info, &size);
        if (info.hid.usUsagePage != 1 || info.hid.usUsage != 5) continue;
        say("  raw device %s", name);
        pads += info.hid.dwVendorId == 0x045e && strstr(name, "IG_") != NULL;
    }
    CHECK(pads == 1);
}

void test_gamepad(void)
{
    static const char *const libraries[] = { "xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll" };
    XINPUT_STATE state;
    XINPUT_CAPABILITIES caps;
    XINPUT_VIBRATION vibration = { 40000, 20000 };

    if (!order("pad 0")) {
        say("  nobody to plug a controller in");
        return;
    }
    for (size_t i = 0; i < COUNT(libraries); i++) {
        HMODULE library = LoadLibraryA(libraries[i]);
        XInputGetState_t get_state = (XInputGetState_t)(void *)GetProcAddress(library, "XInputGetState");
        XInputSetState_t set_state = (XInputSetState_t)(void *)GetProcAddress(library, "XInputSetState");
        XInputGetCapabilities_t get_caps = (XInputGetCapabilities_t)(void *)GetProcAddress(library, "XInputGetCapabilities");
        CHECK(get_state && set_state && get_caps);
        if (!get_state || !set_state || !get_caps) continue;
        CHECK(is_connected(get_state, FALSE));
        CHECK(get_state(0, &state) == ERROR_DEVICE_NOT_CONNECTED);

        double start = milliseconds();
        order("pad 0 0 0 0 0 0 0 0");
        CHECK(is_connected(get_state, TRUE));
        say("  %s: connected after %.0f ms", libraries[i], milliseconds() - start);
        order("pad 0 %d 32767 -32768 -16384 16384 32767 0", A | X | START | LEFT_SHOULDER | UP);
        Sleep(200);
        CHECK(get_state(0, &state) == ERROR_SUCCESS);
        say("  buttons %#x, sticks %d %d %d %d, triggers %d %d", state.Gamepad.wButtons, state.Gamepad.sThumbLX,
            state.Gamepad.sThumbLY, state.Gamepad.sThumbRX, state.Gamepad.sThumbRY, state.Gamepad.bLeftTrigger,
            state.Gamepad.bRightTrigger);
        CHECK(state.Gamepad.wButtons == (XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_X | XINPUT_GAMEPAD_START |
                                         XINPUT_GAMEPAD_LEFT_SHOULDER | XINPUT_GAMEPAD_DPAD_UP));
        // Up is positive for XInput.
        CHECK(state.Gamepad.sThumbLX > 32000 && state.Gamepad.sThumbLY > 32000);
        CHECK(abs(state.Gamepad.sThumbRX + 16384) < 300 && abs(state.Gamepad.sThumbRY + 16384) < 300);
        CHECK(state.Gamepad.bLeftTrigger == 255 && !state.Gamepad.bRightTrigger);
        CHECK(get_caps(0, 0, &caps) == ERROR_SUCCESS && caps.SubType == XINPUT_DEVSUBTYPE_GAMEPAD);
        CHECK(set_state(0, &vibration) == ERROR_SUCCESS);
        Sleep(100);
        CHECK(set_state(0, &(XINPUT_VIBRATION){ 0 }) == ERROR_SUCCESS);
        CHECK(get_state(1, &state) == ERROR_DEVICE_NOT_CONNECTED);
        if (i == 0) {
            check_direct_input();
            check_raw_devices();
        }
        order("pad 0");
        CHECK(is_connected(get_state, FALSE));
        FreeLibrary(library);
    }
}
