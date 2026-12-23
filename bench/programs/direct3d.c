// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Direct3D 9, 11 and 12 draw the same picture, which is read back: a triangle with a compressed
// texture over the color of the background. Nothing is shown.
#include "check.h"
#define WIDL_EXPLICIT_AGGREGATE_RETURNS
#define WIDL_C_INLINE_WRAPPERS
#include <initguid.h>
#include <d3d9.h>
#include <d3d11.h>
#include <d3d12.h>
#include <d3dcompiler.h>
#include <dxgi1_4.h>
#include "compute.h"

enum { SIDE = 64 };

static const char program[] =
    "Texture2D image : register(t0);\n"
    "SamplerState nearest : register(s0);\n"
    "cbuffer Tint : register(b0) { float4 tint; };\n"
    "struct Corner { float4 place : SV_Position; float2 at : AT; };\n"
    "Corner vertex(float2 place : PLACE, float2 at : AT) {\n"
    "    Corner corner;\n"
    "    corner.place = float4(place, 0.5, 1);\n"
    "    corner.at = at;\n"
    "    return corner;\n"
    "}\n"
    "float4 pixel(Corner corner) : SV_Target { return image.Sample(nearest, corner.at) * tint; }\n";

// The half below the diagonal, then one block of BC1: red on the left, green on the right.
static const float corners[3][4] = { { -1, 1, 0, 0 }, { 1, -1, 1, 1 }, { -1, -1, 0, 1 } };
static const unsigned char block[8] = { 0x00, 0xf8, 0xe0, 0x07, 0x50, 0x50, 0x50, 0x50 };
static const float tint[4] = { 1, 0.5f, 1, 1 }, background[4] = { 0, 0, 1, 1 };

struct Code {
    const void *bytes;
    size_t size;
};

static struct Code compile(const char *source, const char *entry, const char *profile)
{
    static pD3DCompile function;
    ID3DBlob *code = NULL, *errors = NULL;

    if (!function) function = (pD3DCompile)(void *)GetProcAddress(LoadLibraryA("d3dcompiler_47.dll"), "D3DCompile");
    CHECK(function != NULL);
    if (function) function(source, strlen(source), NULL, NULL, NULL, entry, profile, 0, 0, &code, &errors);
    if (errors && !code) say("  %s: %s", profile, (char *)ID3D10Blob_GetBufferPointer(errors));
    CHECK(code != NULL);
    if (!code) return (struct Code){ 0 };
    return (struct Code){ ID3D10Blob_GetBufferPointer(code), ID3D10Blob_GetBufferSize(code) };
}

static BOOL is_near(const unsigned char *pixel, BOOL is_blue_first, int red, int green, int blue)
{
    int found[3] = { pixel[is_blue_first ? 2 : 0], pixel[1], pixel[is_blue_first ? 0 : 2] };

    if (abs(found[0] - red) <= 2 && abs(found[1] - green) <= 2 && abs(found[2] - blue) <= 2) return TRUE;
    say("  color %d %d %d instead of %d %d %d", found[0], found[1], found[2], red, green, blue);
    return FALSE;
}

static void check_drawing(const void *pixels, size_t pitch, BOOL is_blue_first)
{
    const unsigned char *bytes = pixels;
#define PIXEL(x, y) (bytes + (y) * pitch + 4 * (x))
    CHECK(is_near(PIXEL(5, 58), is_blue_first, 255, 0, 0));
    CHECK(is_near(PIXEL(50, 60), is_blue_first, 0, 128, 0));
    CHECK(is_near(PIXEL(60, 5), is_blue_first, 0, 0, 255));
    CHECK(is_near(PIXEL(40, 20), is_blue_first, 0, 0, 255));
#undef PIXEL
}

void test_direct3d9(void)
{
    static const char shaders[] =
        "sampler image : register(s0);\n"
        "float4 tint : register(c0);\n"
        "void vertex(float2 place : POSITION, inout float2 at : TEXCOORD0, out float4 there : POSITION) {\n"
        "    there = float4(place, 0.5, 1);\n"
        "}\n"
        "float4 pixel(float2 at : TEXCOORD0) : COLOR { return tex2D(image, at) * tint; }\n";
    static const D3DVERTEXELEMENT9 layout[] = {
        { 0, 0, D3DDECLTYPE_FLOAT2, 0, D3DDECLUSAGE_POSITION, 0 },
        { 0, 8, D3DDECLTYPE_FLOAT2, 0, D3DDECLUSAGE_TEXCOORD, 0 },
        D3DDECL_END(),
    };
    IDirect3D9 *(WINAPI * create)(UINT) = (void *)GetProcAddress(LoadLibraryA("d3d9.dll"), "Direct3DCreate9");
    IDirect3D9 *api = create ? create(D3D_SDK_VERSION) : NULL;
    IDirect3DDevice9 *device = NULL;
    HWND window = CreateWindowA("static", "", WS_OVERLAPPEDWINDOW, 0, 0, 320, 240, NULL, NULL, NULL, NULL);
    D3DPRESENT_PARAMETERS parameters = {
        .BackBufferWidth = SIDE,
        .BackBufferHeight = SIDE,
        .BackBufferFormat = D3DFMT_X8R8G8B8,
        .SwapEffect = D3DSWAPEFFECT_DISCARD,
        .hDeviceWindow = window,
        .Windowed = TRUE,
        .EnableAutoDepthStencil = TRUE,
        .AutoDepthStencilFormat = D3DFMT_D24S8,
    };
    D3DADAPTER_IDENTIFIER9 adapter;
    D3DCAPS9 caps;

    CHECK(api != NULL);
    if (!api) return;
    GOOD(IDirect3D9_GetAdapterIdentifier(api, 0, 0, &adapter));
    GOOD(IDirect3D9_GetDeviceCaps(api, 0, D3DDEVTYPE_HAL, &caps));
    say("  %s, vertices %lx, pixels %lx, %lu modes", adapter.Description, caps.VertexShaderVersion & 0xffff,
        caps.PixelShaderVersion & 0xffff, (unsigned long)IDirect3D9_GetAdapterModeCount(api, 0, D3DFMT_X8R8G8B8));
    CHECK(caps.VertexShaderVersion >= D3DVS_VERSION(3, 0) && caps.PixelShaderVersion >= D3DPS_VERSION(3, 0));
    GOOD(IDirect3D9_CheckDeviceFormat(api, 0, D3DDEVTYPE_HAL, D3DFMT_X8R8G8B8, 0, D3DRTYPE_TEXTURE, D3DFMT_DXT5));
    GOOD(IDirect3D9_CreateDevice(api, 0, D3DDEVTYPE_HAL, window, D3DCREATE_HARDWARE_VERTEXPROCESSING, &parameters,
                                 &device));
    if (!device) return;

    IDirect3DSurface9 *target = NULL, *copy = NULL;
    IDirect3DTexture9 *texture = NULL;
    IDirect3DVertexDeclaration9 *declaration = NULL;
    IDirect3DVertexShader9 *vertex = NULL;
    IDirect3DPixelShader9 *pixel = NULL;
    D3DLOCKED_RECT locked;
    GOOD(IDirect3DDevice9_CreateRenderTarget(device, SIDE, SIDE, D3DFMT_A8R8G8B8, D3DMULTISAMPLE_NONE, 0, FALSE,
                                             &target, NULL));
    GOOD(IDirect3DDevice9_CreateOffscreenPlainSurface(device, SIDE, SIDE, D3DFMT_A8R8G8B8, D3DPOOL_SYSTEMMEM, &copy,
                                                      NULL));
    GOOD(IDirect3DDevice9_CreateTexture(device, 4, 4, 1, 0, D3DFMT_DXT1, D3DPOOL_MANAGED, &texture, NULL));
    GOOD(IDirect3DTexture9_LockRect(texture, 0, &locked, NULL, 0));
    memcpy(locked.pBits, block, sizeof block);
    GOOD(IDirect3DTexture9_UnlockRect(texture, 0));
    GOOD(IDirect3DDevice9_CreateVertexDeclaration(device, layout, &declaration));
    struct Code code = compile(shaders, "vertex", "vs_3_0");
    if (code.bytes) GOOD(IDirect3DDevice9_CreateVertexShader(device, code.bytes, &vertex));
    code = compile(shaders, "pixel", "ps_3_0");
    if (code.bytes) GOOD(IDirect3DDevice9_CreatePixelShader(device, code.bytes, &pixel));

    // With shaders, then as the games before them did.
    for (int has_shaders = 1; has_shaders >= 0; has_shaders--) {
        GOOD(IDirect3DDevice9_SetRenderTarget(device, 0, target));
        GOOD(IDirect3DDevice9_Clear(device, 0, NULL, D3DCLEAR_TARGET | D3DCLEAR_ZBUFFER, 0xff0000ff, 1, 0));
        GOOD(IDirect3DDevice9_BeginScene(device));
        GOOD(IDirect3DDevice9_SetTexture(device, 0, (IDirect3DBaseTexture9 *)texture));
        GOOD(IDirect3DDevice9_SetRenderState(device, D3DRS_CULLMODE, D3DCULL_NONE));
        if (has_shaders) {
            GOOD(IDirect3DDevice9_SetVertexDeclaration(device, declaration));
            GOOD(IDirect3DDevice9_SetVertexShader(device, vertex));
            GOOD(IDirect3DDevice9_SetPixelShader(device, pixel));
            GOOD(IDirect3DDevice9_SetPixelShaderConstantF(device, 0, tint, 1));
            GOOD(IDirect3DDevice9_DrawPrimitiveUP(device, D3DPT_TRIANGLELIST, 1, corners, sizeof *corners));
        } else {
            struct {
                float x, y, z, w;
                DWORD color;
                float u, v;
            } old[3];
            for (int i = 0; i < 3; i++) {
                old[i].x = (corners[i][0] + 1) * SIDE / 2 - 0.5f;
                old[i].y = (1 - corners[i][1]) * SIDE / 2 - 0.5f;
                old[i].z = 0.5f;
                old[i].w = 1;
                old[i].color = 0xffff80ff;
                old[i].u = corners[i][2];
                old[i].v = corners[i][3];
            }
            GOOD(IDirect3DDevice9_SetVertexShader(device, NULL));
            GOOD(IDirect3DDevice9_SetPixelShader(device, NULL));
            GOOD(IDirect3DDevice9_SetFVF(device, D3DFVF_XYZRHW | D3DFVF_DIFFUSE | D3DFVF_TEX1));
            GOOD(IDirect3DDevice9_DrawPrimitiveUP(device, D3DPT_TRIANGLELIST, 1, old, sizeof *old));
        }
        GOOD(IDirect3DDevice9_EndScene(device));
        GOOD(IDirect3DDevice9_GetRenderTargetData(device, target, copy));
        GOOD(IDirect3DSurface9_LockRect(copy, &locked, NULL, D3DLOCK_READONLY));
        check_drawing(locked.pBits, locked.Pitch, TRUE);
        IDirect3DSurface9_UnlockRect(copy);
    }
    IDirect3DDevice9_Release(device);
    IDirect3D9_Release(api);
    DestroyWindow(window);
}

void test_direct3d11(void)
{
    static const D3D_FEATURE_LEVEL levels[] = { D3D_FEATURE_LEVEL_12_1, D3D_FEATURE_LEVEL_12_0, D3D_FEATURE_LEVEL_11_1,
                                                D3D_FEATURE_LEVEL_11_0 };
    static const D3D11_INPUT_ELEMENT_DESC layout[] = {
        { "PLACE", 0, DXGI_FORMAT_R32G32_FLOAT, 0, 0, D3D11_INPUT_PER_VERTEX_DATA, 0 },
        { "AT", 0, DXGI_FORMAT_R32G32_FLOAT, 0, 8, D3D11_INPUT_PER_VERTEX_DATA, 0 },
    };
    static const DXGI_FORMAT compressed[] = {
        DXGI_FORMAT_BC1_UNORM, DXGI_FORMAT_BC2_UNORM, DXGI_FORMAT_BC3_UNORM, DXGI_FORMAT_BC4_UNORM,
        DXGI_FORMAT_BC5_UNORM, DXGI_FORMAT_BC6H_UF16, DXGI_FORMAT_BC7_UNORM,
    };
    PFN_D3D11_CREATE_DEVICE create = (void *)GetProcAddress(LoadLibraryA("d3d11.dll"), "D3D11CreateDevice");
    ID3D11Device *device = NULL;
    ID3D11DeviceContext *context = NULL;
    D3D_FEATURE_LEVEL level = 0;

    CHECK(create != NULL);
    if (create)
        GOOD(create(NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, levels, COUNT(levels), D3D11_SDK_VERSION, &device, &level,
                    &context));
    if (!device) return;
    IDXGIDevice *link;
    IDXGIAdapter *adapter;
    DXGI_ADAPTER_DESC description;
    GOOD(ID3D11Device_QueryInterface(device, &IID_IDXGIDevice, (void **)&link));
    GOOD(IDXGIDevice_GetAdapter(link, &adapter));
    GOOD(IDXGIAdapter_GetDesc(adapter, &description));
    say("  %ls, level %x, %u MB", description.Description, level, (unsigned)(description.DedicatedVideoMemory >> 20));
    CHECK(level >= D3D_FEATURE_LEVEL_11_0);
    for (int i = 0; i < COUNT(compressed); i++) {
        UINT support = 0;
        GOOD(ID3D11Device_CheckFormatSupport(device, compressed[i], &support));
        CHECK(support & D3D11_FORMAT_SUPPORT_SHADER_SAMPLE);
    }

    D3D11_TEXTURE2D_DESC surface = {
        SIDE, SIDE, 1, 1, DXGI_FORMAT_R8G8B8A8_UNORM, { 1 }, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET
    };
    D3D11_TEXTURE2D_DESC small = {
        4, 4, 1, 1, DXGI_FORMAT_BC1_UNORM, { 1 }, D3D11_USAGE_IMMUTABLE, D3D11_BIND_SHADER_RESOURCE
    };
    D3D11_SUBRESOURCE_DATA pixels = { block, 8 }, points = { corners }, constant = { tint };
    D3D11_BUFFER_DESC vertices = { sizeof corners, D3D11_USAGE_IMMUTABLE, D3D11_BIND_VERTEX_BUFFER };
    D3D11_BUFFER_DESC constants = { sizeof tint, D3D11_USAGE_IMMUTABLE, D3D11_BIND_CONSTANT_BUFFER };
    D3D11_BUFFER_DESC numbers = {
        4 * 256, D3D11_USAGE_DEFAULT, D3D11_BIND_UNORDERED_ACCESS, 0, D3D11_RESOURCE_MISC_BUFFER_STRUCTURED, 4
    };
    D3D11_SAMPLER_DESC sampling = { D3D11_FILTER_MIN_MAG_MIP_POINT, D3D11_TEXTURE_ADDRESS_CLAMP,
                                    D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE_ADDRESS_CLAMP };
    D3D11_RASTERIZER_DESC raster = { D3D11_FILL_SOLID, D3D11_CULL_NONE, .DepthClipEnable = TRUE };
    ID3D11Texture2D *target = NULL, *copy = NULL, *texture = NULL;
    ID3D11Buffer *vertex_buffer = NULL, *constant_buffer = NULL, *results = NULL, *read = NULL;
    ID3D11RenderTargetView *view = NULL;
    ID3D11ShaderResourceView *image = NULL;
    ID3D11UnorderedAccessView *written = NULL;
    ID3D11SamplerState *sampler = NULL;
    ID3D11RasterizerState *rasterizer = NULL;
    ID3D11InputLayout *input = NULL;
    ID3D11VertexShader *vertex = NULL;
    ID3D11PixelShader *pixel = NULL;
    ID3D11ComputeShader *computer = NULL;
    GOOD(ID3D11Device_CreateTexture2D(device, &surface, NULL, &target));
    GOOD(ID3D11Device_CreateRenderTargetView(device, (ID3D11Resource *)target, NULL, &view));
    surface.BindFlags = 0;
    surface.Usage = D3D11_USAGE_STAGING;
    surface.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
    GOOD(ID3D11Device_CreateTexture2D(device, &surface, NULL, &copy));
    GOOD(ID3D11Device_CreateTexture2D(device, &small, &pixels, &texture));
    GOOD(ID3D11Device_CreateShaderResourceView(device, (ID3D11Resource *)texture, NULL, &image));
    GOOD(ID3D11Device_CreateBuffer(device, &vertices, &points, &vertex_buffer));
    GOOD(ID3D11Device_CreateBuffer(device, &constants, &constant, &constant_buffer));
    GOOD(ID3D11Device_CreateBuffer(device, &numbers, NULL, &results));
    GOOD(ID3D11Device_CreateUnorderedAccessView(device, (ID3D11Resource *)results, NULL, &written));
    numbers.Usage = D3D11_USAGE_STAGING;
    numbers.BindFlags = 0;
    numbers.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
    GOOD(ID3D11Device_CreateBuffer(device, &numbers, NULL, &read));
    GOOD(ID3D11Device_CreateSamplerState(device, &sampling, &sampler));
    GOOD(ID3D11Device_CreateRasterizerState(device, &raster, &rasterizer));
    struct Code code = compile(program, "vertex", "vs_5_0");
    GOOD(ID3D11Device_CreateVertexShader(device, code.bytes, code.size, NULL, &vertex));
    GOOD(ID3D11Device_CreateInputLayout(device, layout, COUNT(layout), code.bytes, code.size, &input));
    code = compile(program, "pixel", "ps_5_0");
    GOOD(ID3D11Device_CreatePixelShader(device, code.bytes, code.size, NULL, &pixel));
    GOOD(ID3D11Device_CreateComputeShader(device, compute, sizeof compute, NULL, &computer));

    D3D11_VIEWPORT port = { 0, 0, SIDE, SIDE, 0, 1 };
    UINT stride = sizeof *corners, offset = 0;
    ID3D11DeviceContext_ClearRenderTargetView(context, view, background);
    ID3D11DeviceContext_OMSetRenderTargets(context, 1, &view, NULL);
    ID3D11DeviceContext_RSSetViewports(context, 1, &port);
    ID3D11DeviceContext_RSSetState(context, rasterizer);
    ID3D11DeviceContext_IASetInputLayout(context, input);
    ID3D11DeviceContext_IASetVertexBuffers(context, 0, 1, &vertex_buffer, &stride, &offset);
    ID3D11DeviceContext_IASetPrimitiveTopology(context, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    ID3D11DeviceContext_VSSetShader(context, vertex, NULL, 0);
    ID3D11DeviceContext_PSSetShader(context, pixel, NULL, 0);
    ID3D11DeviceContext_PSSetShaderResources(context, 0, 1, &image);
    ID3D11DeviceContext_PSSetSamplers(context, 0, 1, &sampler);
    ID3D11DeviceContext_PSSetConstantBuffers(context, 0, 1, &constant_buffer);
    ID3D11DeviceContext_Draw(context, 3, 0);
    ID3D11DeviceContext_CSSetShader(context, computer, NULL, 0);
    ID3D11DeviceContext_CSSetUnorderedAccessViews(context, 0, 1, &written, NULL);
    ID3D11DeviceContext_Dispatch(context, 4, 1, 1);
    ID3D11DeviceContext_CopyResource(context, (ID3D11Resource *)copy, (ID3D11Resource *)target);
    ID3D11DeviceContext_CopyResource(context, (ID3D11Resource *)read, (ID3D11Resource *)results);
    D3D11_MAPPED_SUBRESOURCE mapped;
    GOOD(ID3D11DeviceContext_Map(context, (ID3D11Resource *)copy, 0, D3D11_MAP_READ, 0, &mapped));
    check_drawing(mapped.pData, mapped.RowPitch, FALSE);
    ID3D11DeviceContext_Unmap(context, (ID3D11Resource *)copy, 0);
    GOOD(ID3D11DeviceContext_Map(context, (ID3D11Resource *)read, 0, D3D11_MAP_READ, 0, &mapped));
    const unsigned *values = mapped.pData;
    CHECK(values[0] == 7 && values[100] == 10007 && values[255] == 65032);
    ID3D11DeviceContext_Unmap(context, (ID3D11Resource *)read, 0);
    GOOD(ID3D11Device_GetDeviceRemovedReason(device));
    ID3D11DeviceContext_Release(context);
    ID3D11Device_Release(device);
}

static ID3D12Resource *memory(ID3D12Device *device, D3D12_HEAP_TYPE kind, size_t size, const void *content)
{
    D3D12_HEAP_PROPERTIES heap = { kind };
    D3D12_RESOURCE_DESC description = {
        .Dimension = D3D12_RESOURCE_DIMENSION_BUFFER,
        .Width = size,
        .Height = 1,
        .DepthOrArraySize = 1,
        .MipLevels = 1,
        .SampleDesc = { 1 },
        .Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
    };
    D3D12_RESOURCE_STATES state = kind == D3D12_HEAP_TYPE_READBACK ? D3D12_RESOURCE_STATE_COPY_DEST
                                                                   : D3D12_RESOURCE_STATE_GENERIC_READ;
    ID3D12Resource *buffer = NULL;
    void *bytes;

    GOOD(ID3D12Device_CreateCommittedResource(device, &heap, 0, &description, state, NULL, &IID_ID3D12Resource,
                                              (void **)&buffer));
    if (buffer && content) {
        GOOD(ID3D12Resource_Map(buffer, 0, NULL, &bytes));
        memcpy(bytes, content, size);
        ID3D12Resource_Unmap(buffer, 0, NULL);
    }
    return buffer;
}

static void change_state(ID3D12GraphicsCommandList *list, ID3D12Resource *resource, D3D12_RESOURCE_STATES before,
                         D3D12_RESOURCE_STATES after)
{
    D3D12_RESOURCE_BARRIER barrier = {
        .Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        .Transition = { resource, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES, before, after },
    };

    ID3D12GraphicsCommandList_ResourceBarrier(list, 1, &barrier);
}

void test_direct3d12(void)
{
    static const D3D12_INPUT_ELEMENT_DESC layout[] = {
        { "PLACE", 0, DXGI_FORMAT_R32G32_FLOAT, 0, 0, D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA, 0 },
        { "AT", 0, DXGI_FORMAT_R32G32_FLOAT, 0, 8, D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA, 0 },
    };
    HMODULE library = LoadLibraryA("d3d12.dll");
    PFN_D3D12_CREATE_DEVICE create = (void *)GetProcAddress(library, "D3D12CreateDevice");
    PFN_D3D12_SERIALIZE_ROOT_SIGNATURE serialize = (void *)GetProcAddress(library, "D3D12SerializeRootSignature");
    ID3D12Device *device = NULL;
    D3D12_FEATURE_DATA_D3D12_OPTIONS options = { 0 };
    D3D12_FEATURE_DATA_SHADER_MODEL model = { D3D_SHADER_MODEL_6_6 };
    D3D_FEATURE_LEVEL lowest = GetEnvironmentVariableA("DIRECTEC_BENCH", NULL, 0) ? D3D_FEATURE_LEVEL_11_0
                                                                                  : D3D_FEATURE_LEVEL_12_0;
    HRESULT result = E_FAIL;

    CHECK(create && serialize);
    // The software driver of the bench has a part of level 12_0 only.
    if (create) result = create(NULL, lowest, &IID_ID3D12Device, (void **)&device);
    if (FAILED(result)) say("  D3D12CreateDevice: %#lx", result);
    CHECK(device != NULL);
    if (!device) return;
    GOOD(ID3D12Device_CheckFeatureSupport(device, D3D12_FEATURE_D3D12_OPTIONS, &options, sizeof options));
    ID3D12Device_CheckFeatureSupport(device, D3D12_FEATURE_SHADER_MODEL, &model, sizeof model);
    say("  shader model %x, resource binding %d, tiled resources %d", model.HighestShaderModel,
        options.ResourceBindingTier, options.TiledResourcesTier);

    D3D12_DESCRIPTOR_RANGE range = { D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 1 };
    D3D12_ROOT_PARAMETER roots[2] = {
        { .ParameterType = D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE, .DescriptorTable = { 1, &range } },
        { .ParameterType = D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS, .Constants = { 0, 0, 4 } },
    };
    D3D12_STATIC_SAMPLER_DESC sampler = {
        .Filter = D3D12_FILTER_MIN_MAG_MIP_POINT,
        .AddressU = D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        .AddressV = D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        .AddressW = D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        .ShaderVisibility = D3D12_SHADER_VISIBILITY_PIXEL,
    };
    D3D12_ROOT_SIGNATURE_DESC signature = { 2, roots, 1, &sampler,
                                            D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT };
    struct Code vertex = compile(program, "vertex", "vs_5_0"), pixel = compile(program, "pixel", "ps_5_0");
    ID3DBlob *serialized = NULL;
    ID3D12RootSignature *root = NULL;
    ID3D12PipelineState *pipeline = NULL;
    GOOD(serialize(&signature, D3D_ROOT_SIGNATURE_VERSION_1, &serialized, NULL));
    if (!serialized || !vertex.bytes || !pixel.bytes) return;
    GOOD(ID3D12Device_CreateRootSignature(device, 0, ID3D10Blob_GetBufferPointer(serialized),
                                          ID3D10Blob_GetBufferSize(serialized), &IID_ID3D12RootSignature,
                                          (void **)&root));
    D3D12_GRAPHICS_PIPELINE_STATE_DESC state = {
        .pRootSignature = root,
        .VS = { vertex.bytes, vertex.size },
        .PS = { pixel.bytes, pixel.size },
        .BlendState.RenderTarget[0].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL,
        .SampleMask = ~0u,
        .RasterizerState = { D3D12_FILL_MODE_SOLID, D3D12_CULL_MODE_NONE, .DepthClipEnable = TRUE },
        .InputLayout = { layout, COUNT(layout) },
        .PrimitiveTopologyType = D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
        .NumRenderTargets = 1,
        .RTVFormats[0] = DXGI_FORMAT_R8G8B8A8_UNORM,
        .SampleDesc = { 1 },
    };
    GOOD(ID3D12Device_CreateGraphicsPipelineState(device, &state, &IID_ID3D12PipelineState, (void **)&pipeline));

    D3D12_HEAP_PROPERTIES local = { D3D12_HEAP_TYPE_DEFAULT };
    D3D12_RESOURCE_DESC surface = {
        .Dimension = D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        .Width = SIDE,
        .Height = SIDE,
        .DepthOrArraySize = 1,
        .MipLevels = 1,
        .Format = DXGI_FORMAT_R8G8B8A8_UNORM,
        .SampleDesc = { 1 },
        .Flags = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
    };
    D3D12_CLEAR_VALUE clear = { DXGI_FORMAT_R8G8B8A8_UNORM, { { 0, 0, 1, 1 } } };
    ID3D12Resource *target = NULL, *texture = NULL;
    GOOD(ID3D12Device_CreateCommittedResource(device, &local, 0, &surface, D3D12_RESOURCE_STATE_RENDER_TARGET, &clear,
                                              &IID_ID3D12Resource, (void **)&target));
    surface.Width = surface.Height = 4;
    surface.Format = DXGI_FORMAT_BC1_UNORM;
    surface.Flags = 0;
    GOOD(ID3D12Device_CreateCommittedResource(device, &local, 0, &surface, D3D12_RESOURCE_STATE_COPY_DEST, NULL,
                                              &IID_ID3D12Resource, (void **)&texture));
    ID3D12Resource *points = memory(device, D3D12_HEAP_TYPE_UPLOAD, sizeof corners, corners);
    unsigned char padded[256] = { 0 };
    memcpy(padded, block, sizeof block);
    ID3D12Resource *upload = memory(device, D3D12_HEAP_TYPE_UPLOAD, sizeof padded, padded);
    ID3D12Resource *copy = memory(device, D3D12_HEAP_TYPE_READBACK, 256 * SIDE, NULL);

    D3D12_DESCRIPTOR_HEAP_DESC views = { D3D12_DESCRIPTOR_HEAP_TYPE_RTV, 1 },
                               images = { D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, 1,
                                          D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE };
    ID3D12DescriptorHeap *view_heap = NULL, *image_heap = NULL;
    D3D12_CPU_DESCRIPTOR_HANDLE view, image;
    D3D12_GPU_DESCRIPTOR_HANDLE table;
    GOOD(ID3D12Device_CreateDescriptorHeap(device, &views, &IID_ID3D12DescriptorHeap, (void **)&view_heap));
    GOOD(ID3D12Device_CreateDescriptorHeap(device, &images, &IID_ID3D12DescriptorHeap, (void **)&image_heap));
    if (!view_heap || !image_heap) return;
    view = ID3D12DescriptorHeap_GetCPUDescriptorHandleForHeapStart(view_heap);
    image = ID3D12DescriptorHeap_GetCPUDescriptorHandleForHeapStart(image_heap);
    table = ID3D12DescriptorHeap_GetGPUDescriptorHandleForHeapStart(image_heap);
    ID3D12Device_CreateRenderTargetView(device, target, NULL, view);
    ID3D12Device_CreateShaderResourceView(device, texture, NULL, image);

    D3D12_COMMAND_QUEUE_DESC direct = { D3D12_COMMAND_LIST_TYPE_DIRECT };
    ID3D12CommandQueue *queue = NULL;
    ID3D12CommandAllocator *allocator = NULL;
    ID3D12GraphicsCommandList *list = NULL;
    ID3D12Fence *fence = NULL;
    GOOD(ID3D12Device_CreateCommandQueue(device, &direct, &IID_ID3D12CommandQueue, (void **)&queue));
    GOOD(ID3D12Device_CreateCommandAllocator(device, D3D12_COMMAND_LIST_TYPE_DIRECT, &IID_ID3D12CommandAllocator,
                                             (void **)&allocator));
    GOOD(ID3D12Device_CreateCommandList(device, 0, D3D12_COMMAND_LIST_TYPE_DIRECT, allocator, pipeline,
                                        &IID_ID3D12GraphicsCommandList, (void **)&list));
    GOOD(ID3D12Device_CreateFence(device, 0, 0, &IID_ID3D12Fence, (void **)&fence));
    if (!list || !fence || !target || !texture) return;

    D3D12_TEXTURE_COPY_LOCATION from = { upload, D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                                         .PlacedFootprint = { 0, { DXGI_FORMAT_BC1_UNORM, 4, 4, 1, 256 } } };
    D3D12_TEXTURE_COPY_LOCATION to = { texture, D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX };
    D3D12_VIEWPORT port = { 0, 0, SIDE, SIDE, 0, 1 };
    D3D12_RECT whole = { 0, 0, SIDE, SIDE };
    D3D12_VERTEX_BUFFER_VIEW vertices = { ID3D12Resource_GetGPUVirtualAddress(points), sizeof corners,
                                          sizeof *corners };
    ID3D12GraphicsCommandList_CopyTextureRegion(list, &to, 0, 0, 0, &from, NULL);
    change_state(list, texture, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
    ID3D12GraphicsCommandList_ClearRenderTargetView(list, view, background, 0, NULL);
    ID3D12GraphicsCommandList_OMSetRenderTargets(list, 1, &view, FALSE, NULL);
    ID3D12GraphicsCommandList_SetGraphicsRootSignature(list, root);
    ID3D12GraphicsCommandList_SetDescriptorHeaps(list, 1, &image_heap);
    ID3D12GraphicsCommandList_SetGraphicsRootDescriptorTable(list, 0, table);
    ID3D12GraphicsCommandList_SetGraphicsRoot32BitConstants(list, 1, 4, tint, 0);
    ID3D12GraphicsCommandList_RSSetViewports(list, 1, &port);
    ID3D12GraphicsCommandList_RSSetScissorRects(list, 1, &whole);
    ID3D12GraphicsCommandList_IASetPrimitiveTopology(list, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    ID3D12GraphicsCommandList_IASetVertexBuffers(list, 0, 1, &vertices);
    ID3D12GraphicsCommandList_DrawInstanced(list, 3, 1, 0, 0);
    change_state(list, target, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_SOURCE);
    D3D12_TEXTURE_COPY_LOCATION drawn = { target, D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX };
    D3D12_TEXTURE_COPY_LOCATION back = { copy, D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                                         .PlacedFootprint = { 0, { DXGI_FORMAT_R8G8B8A8_UNORM, SIDE, SIDE, 1, 256 } } };
    ID3D12GraphicsCommandList_CopyTextureRegion(list, &back, 0, 0, 0, &drawn, NULL);
    GOOD(ID3D12GraphicsCommandList_Close(list));
    ID3D12CommandList *lists[] = { (ID3D12CommandList *)list };
    HANDLE event = CreateEventA(NULL, FALSE, FALSE, NULL);
    ID3D12CommandQueue_ExecuteCommandLists(queue, 1, lists);
    GOOD(ID3D12CommandQueue_Signal(queue, fence, 1));
    GOOD(ID3D12Fence_SetEventOnCompletion(fence, 1, event));
    CHECK(WaitForSingleObject(event, 20000) == WAIT_OBJECT_0 && ID3D12Fence_GetCompletedValue(fence) == 1);
    void *bytes;
    GOOD(ID3D12Resource_Map(copy, 0, NULL, &bytes));
    check_drawing(bytes, 256, FALSE);
    ID3D12Resource_Unmap(copy, 0, NULL);
    GOOD(ID3D12Device_GetDeviceRemovedReason(device));
    CloseHandle(event);
    ID3D12Device_Release(device);
}
