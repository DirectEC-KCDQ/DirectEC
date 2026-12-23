// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// The images that games give to the screen with Direct3D 9, 11 and 12: what the player sees of
// them, how often they change, and what happens when their size does.
#include "check.h"
#define WIDL_EXPLICIT_AGGREGATE_RETURNS
#define WIDL_C_INLINE_WRAPPERS
#include <d3d9.h>
#include <d3d11_1.h>
#include <d3d12.h>
#include <dxgi1_4.h>

enum { IMAGES = 3 };

struct Api {
    BOOL (*open)(HWND window, int width, int height);
    // The four colors of `open_window`.
    void (*draw)(void);
    // `interval` counts the turns of the screen, 0 meaning at once.
    HRESULT (*present)(int interval);
    HRESULT (*resize)(int width, int height);
    HRESULT (*switch_mode)(BOOL is_fullscreen, int width, int height);
    void (*close)(void);
    int longest_interval;
};

static const float colors[4][4] = { { 1, 0, 0, 1 }, { 0, 1, 0, 1 }, { 0, 0, 1, 1 }, { 1, 1, 1, 1 } };

static RECT part_of(int width, int height, int index)
{
    int x = index % 2, y = index / 2;

    return (RECT){ x * width / 2, y * height / 2, (x + 1) * width / 2, (y + 1) * height / 2 };
}

// Direct3D 9

static struct {
    IDirect3DDevice9 *device;
    D3DPRESENT_PARAMETERS parameters;
} nine;

static BOOL open9(HWND window, int width, int height)
{
    IDirect3D9 *(WINAPI * create)(UINT) = (void *)GetProcAddress(LoadLibraryA("d3d9.dll"), "Direct3DCreate9");
    IDirect3D9 *api = create ? create(D3D_SDK_VERSION) : NULL;

    nine.parameters = (D3DPRESENT_PARAMETERS){
        .BackBufferWidth = width,
        .BackBufferHeight = height,
        .BackBufferFormat = D3DFMT_X8R8G8B8,
        .BackBufferCount = 1,
        .SwapEffect = D3DSWAPEFFECT_DISCARD,
        .hDeviceWindow = window,
        .Windowed = TRUE,
        .PresentationInterval = D3DPRESENT_INTERVAL_ONE,
    };
    CHECK(api != NULL);
    if (!api) return FALSE;
    GOOD(IDirect3D9_CreateDevice(api, 0, D3DDEVTYPE_HAL, window, D3DCREATE_HARDWARE_VERTEXPROCESSING, &nine.parameters,
                                 &nine.device));
    IDirect3D9_Release(api);
    return nine.device != NULL;
}

static void draw9(void)
{
    for (int i = 0; i < 4; i++) {
        RECT part = part_of(nine.parameters.BackBufferWidth, nine.parameters.BackBufferHeight, i);
        const float *color = colors[i];
        GOOD(IDirect3DDevice9_Clear(nine.device, 1, (D3DRECT *)&part, D3DCLEAR_TARGET,
                                    D3DCOLOR_COLORVALUE(color[0], color[1], color[2], 1), 1, 0));
    }
}

static HRESULT reset9(void)
{
    // Direct3D writes in them.
    D3DPRESENT_PARAMETERS parameters = nine.parameters;

    return IDirect3DDevice9_Reset(nine.device, &parameters);
}

static HRESULT present9(int interval)
{
    UINT wanted = interval ? D3DPRESENT_INTERVAL_ONE : D3DPRESENT_INTERVAL_IMMEDIATE;

    if (wanted != nine.parameters.PresentationInterval) {
        nine.parameters.PresentationInterval = wanted;
        GOOD(reset9());
        draw9();
    }
    return IDirect3DDevice9_Present(nine.device, NULL, NULL, NULL, NULL);
}

static HRESULT resize9(int width, int height)
{
    nine.parameters.BackBufferWidth = width;
    nine.parameters.BackBufferHeight = height;
    return reset9();
}

static HRESULT switch_mode9(BOOL is_fullscreen, int width, int height)
{
    nine.parameters.Windowed = !is_fullscreen;
    return resize9(width, height);
}

static void close9(void)
{
    CHECK(IDirect3DDevice9_Release(nine.device) == 0);
}

// What Direct3D 11 and 12 share

static struct {
    IDXGISwapChain3 *chain;
    int width, height;
} screen;

static BOOL open_chain(IUnknown *owner, HWND window, int width, int height)
{
    HRESULT(WINAPI * create)(REFIID, void **) = (void *)GetProcAddress(LoadLibraryA("dxgi.dll"), "CreateDXGIFactory1");
    DXGI_SWAP_CHAIN_DESC1 desc = {
        .Width = width,
        .Height = height,
        .Format = DXGI_FORMAT_R8G8B8A8_UNORM,
        .SampleDesc = { 1 },
        .BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT,
        .BufferCount = IMAGES,
        .Scaling = DXGI_SCALING_STRETCH,
        .SwapEffect = DXGI_SWAP_EFFECT_FLIP_DISCARD,
        .Flags = DXGI_SWAP_CHAIN_FLAG_ALLOW_MODE_SWITCH,
    };
    IDXGIFactory2 *factory = NULL;
    IDXGISwapChain1 *chain = NULL;

    CHECK(create != NULL);
    if (create) GOOD(create(&IID_IDXGIFactory2, (void **)&factory));
    if (!factory) return FALSE;
    GOOD(IDXGIFactory2_CreateSwapChainForHwnd(factory, owner, window, &desc, NULL, NULL, &chain));
    if (!chain) return FALSE;
    GOOD(IDXGIFactory2_MakeWindowAssociation(factory, window, DXGI_MWA_NO_ALT_ENTER));
    GOOD(IDXGISwapChain1_QueryInterface(chain, &IID_IDXGISwapChain3, (void **)&screen.chain));
    IDXGISwapChain1_Release(chain);
    IDXGIFactory2_Release(factory);
    screen.width = width;
    screen.height = height;
    return screen.chain != NULL;
}

static HRESULT present_chain(int interval)
{
    return IDXGISwapChain3_Present(screen.chain, interval, 0);
}

static HRESULT resize_chain(int width, int height)
{
    screen.width = width;
    screen.height = height;
    return IDXGISwapChain3_ResizeBuffers(screen.chain, 0, width, height, DXGI_FORMAT_UNKNOWN,
                                         DXGI_SWAP_CHAIN_FLAG_ALLOW_MODE_SWITCH);
}

static HRESULT switch_chain_mode(BOOL is_fullscreen, int width, int height)
{
    DXGI_MODE_DESC mode = { width, height, .Format = DXGI_FORMAT_R8G8B8A8_UNORM };

    if (is_fullscreen) GOOD(IDXGISwapChain3_ResizeTarget(screen.chain, &mode));
    return IDXGISwapChain3_SetFullscreenState(screen.chain, is_fullscreen, NULL);
}

// Direct3D 11

static struct {
    ID3D11Device *device;
    ID3D11DeviceContext1 *context;
} eleven;

static BOOL open11(HWND window, int width, int height)
{
    PFN_D3D11_CREATE_DEVICE create = (void *)GetProcAddress(LoadLibraryA("d3d11.dll"), "D3D11CreateDevice");
    ID3D11DeviceContext *context = NULL;

    CHECK(create != NULL);
    if (create)
        GOOD(create(NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, NULL, 0, D3D11_SDK_VERSION, &eleven.device, NULL, &context));
    if (!context) return FALSE;
    GOOD(ID3D11DeviceContext_QueryInterface(context, &IID_ID3D11DeviceContext1, (void **)&eleven.context));
    ID3D11DeviceContext_Release(context);
    return eleven.context && open_chain((IUnknown *)eleven.device, window, width, height);
}

static void draw11(void)
{
    ID3D11Texture2D *image = NULL;
    ID3D11RenderTargetView *view = NULL;

    GOOD(IDXGISwapChain3_GetBuffer(screen.chain, 0, &IID_ID3D11Texture2D, (void **)&image));
    GOOD(ID3D11Device_CreateRenderTargetView(eleven.device, (ID3D11Resource *)image, NULL, &view));
    for (int i = 0; i < 4; i++) {
        RECT part = part_of(screen.width, screen.height, i);
        ID3D11DeviceContext1_ClearView(eleven.context, (ID3D11View *)view, colors[i], &part, 1);
    }
    ID3D11RenderTargetView_Release(view);
    ID3D11Texture2D_Release(image);
}

static HRESULT resize11(int width, int height)
{
    ID3D11DeviceContext1_ClearState(eleven.context);
    return resize_chain(width, height);
}

static void close11(void)
{
    IDXGISwapChain3_Release(screen.chain);
    ID3D11DeviceContext1_ClearState(eleven.context);
    ID3D11DeviceContext1_Flush(eleven.context);
    ID3D11DeviceContext1_Release(eleven.context);
    ID3D11Device_Release(eleven.device);
}

// Direct3D 12

static struct {
    ID3D12Device *device;
    ID3D12CommandQueue *queue;
    ID3D12CommandAllocator *allocator;
    ID3D12GraphicsCommandList *list;
    ID3D12DescriptorHeap *views;
    ID3D12Fence *fence;
    UINT64 turn;
    HANDLE event;
} twelve;

static BOOL open12(HWND window, int width, int height)
{
    PFN_D3D12_CREATE_DEVICE create = (void *)GetProcAddress(LoadLibraryA("d3d12.dll"), "D3D12CreateDevice");
    D3D12_COMMAND_QUEUE_DESC direct = { D3D12_COMMAND_LIST_TYPE_DIRECT };
    D3D12_DESCRIPTOR_HEAP_DESC views = { D3D12_DESCRIPTOR_HEAP_TYPE_RTV, 1 };

    CHECK(create != NULL);
    if (create) GOOD(create(NULL, D3D_FEATURE_LEVEL_11_0, &IID_ID3D12Device, (void **)&twelve.device));
    if (!twelve.device) return FALSE;
    GOOD(ID3D12Device_CreateCommandQueue(twelve.device, &direct, &IID_ID3D12CommandQueue, (void **)&twelve.queue));
    GOOD(ID3D12Device_CreateCommandAllocator(twelve.device, D3D12_COMMAND_LIST_TYPE_DIRECT, &IID_ID3D12CommandAllocator,
                                             (void **)&twelve.allocator));
    GOOD(ID3D12Device_CreateCommandList(twelve.device, 0, D3D12_COMMAND_LIST_TYPE_DIRECT, twelve.allocator, NULL,
                                        &IID_ID3D12GraphicsCommandList, (void **)&twelve.list));
    GOOD(ID3D12Device_CreateDescriptorHeap(twelve.device, &views, &IID_ID3D12DescriptorHeap, (void **)&twelve.views));
    GOOD(ID3D12Device_CreateFence(twelve.device, 0, 0, &IID_ID3D12Fence, (void **)&twelve.fence));
    if (!twelve.queue || !twelve.list || !twelve.views || !twelve.fence) return FALSE;
    GOOD(ID3D12GraphicsCommandList_Close(twelve.list));
    twelve.event = CreateEventA(NULL, FALSE, FALSE, NULL);
    return open_chain((IUnknown *)twelve.queue, window, width, height);
}

static void finish12(void)
{
    GOOD(ID3D12CommandQueue_Signal(twelve.queue, twelve.fence, ++twelve.turn));
    GOOD(ID3D12Fence_SetEventOnCompletion(twelve.fence, twelve.turn, twelve.event));
    CHECK(WaitForSingleObject(twelve.event, 20000) == WAIT_OBJECT_0);
}

static void draw12(void)
{
    D3D12_CPU_DESCRIPTOR_HANDLE view = ID3D12DescriptorHeap_GetCPUDescriptorHandleForHeapStart(twelve.views);
    ID3D12CommandList *lists[] = { (ID3D12CommandList *)twelve.list };
    ID3D12Resource *image = NULL;
    D3D12_RESOURCE_BARRIER barrier = { .Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION };

    GOOD(IDXGISwapChain3_GetBuffer(screen.chain, IDXGISwapChain3_GetCurrentBackBufferIndex(screen.chain), &IID_ID3D12Resource,
                                   (void **)&image));
    ID3D12Device_CreateRenderTargetView(twelve.device, image, NULL, view);
    GOOD(ID3D12CommandAllocator_Reset(twelve.allocator));
    GOOD(ID3D12GraphicsCommandList_Reset(twelve.list, twelve.allocator, NULL));
    barrier.Transition.pResource = image;
    barrier.Transition.Subresource = D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
    barrier.Transition.StateBefore = D3D12_RESOURCE_STATE_PRESENT;
    barrier.Transition.StateAfter = D3D12_RESOURCE_STATE_RENDER_TARGET;
    ID3D12GraphicsCommandList_ResourceBarrier(twelve.list, 1, &barrier);
    for (int i = 0; i < 4; i++) {
        RECT part = part_of(screen.width, screen.height, i);
        ID3D12GraphicsCommandList_ClearRenderTargetView(twelve.list, view, colors[i], 1, &part);
    }
    barrier.Transition.StateBefore = D3D12_RESOURCE_STATE_RENDER_TARGET;
    barrier.Transition.StateAfter = D3D12_RESOURCE_STATE_PRESENT;
    ID3D12GraphicsCommandList_ResourceBarrier(twelve.list, 1, &barrier);
    GOOD(ID3D12GraphicsCommandList_Close(twelve.list));
    ID3D12CommandQueue_ExecuteCommandLists(twelve.queue, 1, lists);
    finish12();
    ID3D12Resource_Release(image);
}

static HRESULT resize12(int width, int height)
{
    finish12();
    return resize_chain(width, height);
}

static void close12(void)
{
    finish12();
    IDXGISwapChain3_Release(screen.chain);
    CloseHandle(twelve.event);
    ID3D12Fence_Release(twelve.fence);
    ID3D12DescriptorHeap_Release(twelve.views);
    ID3D12GraphicsCommandList_Release(twelve.list);
    ID3D12CommandAllocator_Release(twelve.allocator);
    ID3D12CommandQueue_Release(twelve.queue);
    ID3D12Device_Release(twelve.device);
}

// The checks

static double show(const struct Api *api, int count, int interval)
{
    double start = milliseconds();

    for (int i = 0; i < count; i++) {
        api->draw();
        GOOD(api->present(interval));
        live(0);
    }
    return milliseconds() - start;
}

static void check_pace(const struct Api *api)
{
    DEVMODEA mode = { .dmSize = sizeof mode };

    CHECK(EnumDisplaySettingsA(NULL, ENUM_CURRENT_SETTINGS, &mode));
    for (int interval = 1; interval <= api->longest_interval; interval++) {
        // The first images only fill the queue.
        show(api, 10, interval);
        double turns = show(api, 60 / interval, interval) * mode.dmDisplayFrequency / 1000;
        say("  %d images last %.1f turns of the screen", 60 / interval, turns);
        CHECK(turns > 57 && turns < 63);
    }
    double rate = 200000 / show(api, 200, 0);
    say("  %.0f images per second without waiting", rate);
    CHECK(rate > 1.5 * mode.dmDisplayFrequency);
}

static void check_api(const struct Api *api)
{
    BOOL is_played = GetEnvironmentVariableA("DIRECTEC_BENCH", NULL, 0) != 0;
    HWND window = open_window(WS_POPUP, 0, 0, PANEL_WIDTH, PANEL_HEIGHT);

    if (!api->open(window, PANEL_WIDTH, PANEL_HEIGHT)) return;
    show(api, 5, 1);
    check_four_colors("full", 0, 0, PANEL_WIDTH, PANEL_HEIGHT);

    // Games that draw less than the screen has.
    GOOD(api->resize(640, 360));
    show(api, 5, 1);
    check_four_colors("stretched", 0, 0, PANEL_WIDTH, PANEL_HEIGHT);

    SetWindowPos(window, HWND_TOP, 100, 50, 800, 600, 0);
    live(100);
    GOOD(api->resize(800, 600));
    show(api, 5, 1);
    check_four_colors("centred", (PANEL_WIDTH - 800) / 2, (PANEL_HEIGHT - 600) / 2, 800, 600);

    // The screen of somebody at work is left alone.
    if (is_played) {
        GOOD(api->switch_mode(TRUE, 800, 600));
        live(300);
        GOOD(api->resize(800, 600));
        show(api, 5, 1);
        CHECK(GetSystemMetrics(SM_CXSCREEN) == 800 && GetSystemMetrics(SM_CYSCREEN) == 600);
        check_four_colors("exclusive", (PANEL_WIDTH - 960) / 2, 0, 960, PANEL_HEIGHT);
        GOOD(api->switch_mode(FALSE, 800, 600));
        live(300);
        CHECK(GetSystemMetrics(SM_CXSCREEN) == PANEL_WIDTH);
        SetWindowPos(window, HWND_TOP, 0, 0, PANEL_WIDTH, PANEL_HEIGHT, 0);
        live(100);
        GOOD(api->resize(PANEL_WIDTH, PANEL_HEIGHT));
        show(api, 5, 1);
        check_four_colors("back", 0, 0, PANEL_WIDTH, PANEL_HEIGHT);
    }

    // What the player adds in the side bar while a game runs.
    if (is_played) {
        order("finish 2 -1");
        show(api, 20, 1);
        check_four_colors("between", 0, 0, PANEL_WIDTH, PANEL_HEIGHT);
        GOOD(api->resize(640, 360));
        order("finish 1 30");
        show(api, 20, 1);
        check_four_colors("enlarged", 0, 0, PANEL_WIDTH, PANEL_HEIGHT);
        order("finish 1 -1");
        show(api, 20, 1);
        check_four_colors("alone", 0, 0, PANEL_WIDTH, PANEL_HEIGHT);
    }

    // Small enough for a machine that draws without a graphics processor.
    SetWindowPos(window, HWND_TOP, 0, 0, 320, 180, 0);
    live(100);
    GOOD(api->resize(320, 180));
    // The loader gives the full rate back a few seconds after a game was slow.
    if (is_played) show(api, 200, 1);
    check_pace(api);
    api->close();
    DestroyWindow(window);
}

void test_screen9(void)
{
    check_api(&(struct Api){ open9, draw9, present9, resize9, switch_mode9, close9, 1 });
}

void test_screen11(void)
{
    check_api(&(struct Api){ open11, draw11, present_chain, resize11, switch_chain_mode, close11, 2 });
}

void test_screen12(void)
{
    check_api(&(struct Api){ open12, draw12, present_chain, resize12, switch_chain_mode, close12, 2 });
}
