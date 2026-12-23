// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Text and pictures of menus, launchers and older games, checked in memory.
#include "check.h"
#include <dwrite.h>
#include <gdiplus.h>
#include <wincodec.h>

// The compiler has this one in no library.
static const GUID factory_id = { 0xb859ee5a, 0xd838, 0x4b5b, { 0xa2, 0xe8, 0x1a, 0xdc, 0x7d, 0x93, 0xdb, 0x48 } };

struct canvas {
    HDC dc;
    HBITMAP bitmap;
    int width, height;
    uint32_t *pixels;
};

static struct canvas canvas(int width, int height)
{
    BITMAPINFO info = { { sizeof info.bmiHeader, width, -height, 1, 32, BI_RGB } };
    struct canvas canvas = { CreateCompatibleDC(NULL), NULL, width, height, NULL };

    canvas.bitmap = CreateDIBSection(canvas.dc, &info, DIB_RGB_COLORS, (void **)&canvas.pixels, NULL, 0);
    CHECK(canvas.bitmap && canvas.pixels);
    SelectObject(canvas.dc, canvas.bitmap);
    return canvas;
}

static void drop(struct canvas *canvas)
{
    DeleteDC(canvas->dc);
    DeleteObject(canvas->bitmap);
}

// Draws white on black, and returns a number which stands for the picture. 0: nothing is drawn.
static uint32_t draw(struct canvas *canvas, const WCHAR *font, const WCHAR *text, WCHAR *face, int *missing)
{
    HFONT handle = CreateFontW(-32, 0, 0, 0, FW_NORMAL, FALSE, FALSE, FALSE, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
                               CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, DEFAULT_PITCH, font);
    HGDIOBJ previous = SelectObject(canvas->dc, handle);
    WORD glyphs[64];
    uint32_t sum = 0;

    GdiFlush();
    memset(canvas->pixels, 0, canvas->width * canvas->height * 4);
    SetTextColor(canvas->dc, RGB(255, 255, 255));
    SetBkMode(canvas->dc, TRANSPARENT);
    CHECK(TextOutW(canvas->dc, 4, 4, text, wcslen(text)));
    GdiFlush();
    GetTextFaceW(canvas->dc, LF_FACESIZE, face);
    *missing = 0;
    if (GetGlyphIndicesW(canvas->dc, text, wcslen(text), glyphs, GGI_MARK_NONEXISTING_GLYPHS) != GDI_ERROR)
        for (size_t i = 0; i < wcslen(text); i++) *missing += glyphs[i] == 0xffff;
    for (int i = 0; i < canvas->width * canvas->height; i++)
        if (canvas->pixels[i] & 0xffffff) sum = (sum ^ i ^ (canvas->pixels[i] & 0xff) << 24) * 16777619u + 1;
    DeleteObject(SelectObject(canvas->dc, previous));
    return sum;
}

static void check_direct_write(void)
{
    IDWriteFactory *factory = NULL;
    IDWriteFontCollection *fonts;
    IDWriteTextFormat *format;
    IDWriteTextLayout *layout;
    DWRITE_TEXT_METRICS metrics = { 0 };
    UINT32 index;
    BOOL is_there = FALSE;

    CHECK(SUCCEEDED(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, &factory_id, (IUnknown **)&factory)));
    if (!factory) return;
    CHECK(SUCCEEDED(IDWriteFactory_GetSystemFontCollection(factory, &fonts, FALSE)));
    say("  DirectWrite knows %u families", IDWriteFontCollection_GetFontFamilyCount(fonts));
    CHECK(SUCCEEDED(IDWriteFontCollection_FindFamilyName(fonts, L"Arial", &index, &is_there)) && is_there);
    // The font of the messages of Windows. Chromium stops without it.
    CHECK(SUCCEEDED(IDWriteFontCollection_FindFamilyName(fonts, L"Tahoma", &index, &is_there)) && is_there);
    CHECK(SUCCEEDED(IDWriteFactory_CreateTextFormat(factory, L"Segoe UI", NULL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                                                    DWRITE_FONT_STRETCH_NORMAL, 20, L"fr-FR", &format)));
    CHECK(SUCCEEDED(IDWriteFactory_CreateTextLayout(factory, L"Appuyez sur Entr\u00e9e", 17, format, 1000, 100, &layout)));
    CHECK(SUCCEEDED(IDWriteTextLayout_GetMetrics(layout, &metrics)));
    CHECK(metrics.width > 100 && metrics.width < 300 && metrics.height > 15 && metrics.lineCount == 1);
    IDWriteTextLayout_Release(layout);
    IDWriteTextFormat_Release(format);
    IDWriteFontCollection_Release(fonts);
    IDWriteFactory_Release(factory);
}

void test_fonts(void)
{
    static const WCHAR *const latin[] = {
        L"Arial", L"Times New Roman", L"Courier New", L"Tahoma", L"Verdana", L"Segoe UI", L"MS Shell Dlg", L"Georgia",
        L"Microsoft Sans Serif", L"Trebuchet MS", L"Calibri", L"Consolas", L"Comic Sans MS", L"Impact",
    };
    static const struct {
        const WCHAR *font, *text;
    } others[] = {
        { L"MS Gothic", L"\u65e5\u672c\u8a9e" },          { L"MS UI Gothic", L"\u304b\u306a\u30ab\u30ca" },
        { L"Microsoft YaHei", L"\u7b80\u4f53" },          { L"SimSun", L"\u4e2d\u6587" },
        { L"Microsoft JhengHei", L"\u7e41\u9ad4" },       { L"Malgun Gothic", L"\ud55c\uad6d\uc5b4" },
        { L"Arial", L"\u0420\u0443\u0441\u0441\u043a" },  { L"Arial", L"\u0395\u03bb\u03bb\u03b7" },
    };
    struct canvas area = canvas(640, 64);
    WCHAR face[LF_FACESIZE];
    int missing;

    for (size_t i = 0; i < COUNT(latin); i++) {
        uint32_t picture = draw(&area, latin[i], L"\u00c9\u00e7\u00e0\u0153\u20ac Jeu 123", face, &missing);
        say("  %-20ls %ls%s", latin[i], face, missing ? ", without every letter" : "");
        CHECK(picture && !missing);
    }
    // The same square for every letter means that the font has none of them.
    for (size_t i = 0; i < COUNT(others); i++) {
        WCHAR first[2] = { others[i].text[0] }, second[2] = { others[i].text[1] };
        uint32_t one = draw(&area, others[i].font, first, face, &missing);
        uint32_t two = draw(&area, others[i].font, second, face, &missing);
        say("  %-20ls %ls%s", others[i].font, face, one == two ? ", without these letters" : "");
        CHECK(one && two && one != two);
    }
    drop(&area);

    // Games bring their own fonts.
    static unsigned char data[8 << 20];
    WCHAR path[MAX_PATH];
    DWORD size = 0, count = 0;
    GetWindowsDirectoryW(path, COUNT(path));
    wcscat(path, L"\\Fonts\\tahoma.ttf");
    HANDLE file = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL);
    CHECK(ReadFile(file, data, sizeof data, &size, NULL) && size);
    CloseHandle(file);
    HANDLE font = AddFontMemResourceEx(data, size, NULL, &count);
    CHECK(font && count >= 1 && RemoveFontMemResourceEx(font));
    check_direct_write();
}

enum { WIDTH = 64, HEIGHT = 48 };

// Encodes a picture and reads it again. Returns the biggest difference of a color, or -1.
static int through(IWICImagingFactory *factory, const GUID *container, const uint32_t *pixels, IStream **kept)
{
    IStream *stream = NULL;
    IWICBitmapEncoder *encoder = NULL;
    IWICBitmapFrameEncode *frame = NULL;
    IWICBitmapDecoder *decoder = NULL;
    IWICBitmapFrameDecode *source = NULL;
    IWICFormatConverter *converter = NULL;
    IWICBitmap *bitmap = NULL;
    WICPixelFormatGUID format = GUID_WICPixelFormat24bppBGR;
    UINT width = 0, height = 0;
    uint32_t again[WIDTH * HEIGHT] = { 0 };
    int difference = -1;

    if (FAILED(CreateStreamOnHGlobal(NULL, TRUE, &stream))) return -1;
    if (SUCCEEDED(IWICImagingFactory_CreateBitmapFromMemory(factory, WIDTH, HEIGHT, &GUID_WICPixelFormat32bppBGR, WIDTH * 4,
                                                            WIDTH * HEIGHT * 4, (BYTE *)pixels, &bitmap)) &&
        SUCCEEDED(IWICImagingFactory_CreateEncoder(factory, container, NULL, &encoder)) &&
        SUCCEEDED(IWICBitmapEncoder_Initialize(encoder, stream, WICBitmapEncoderNoCache)) &&
        SUCCEEDED(IWICBitmapEncoder_CreateNewFrame(encoder, &frame, NULL)) &&
        SUCCEEDED(IWICBitmapFrameEncode_Initialize(frame, NULL)) &&
        SUCCEEDED(IWICBitmapFrameEncode_SetSize(frame, WIDTH, HEIGHT)) &&
        SUCCEEDED(IWICBitmapFrameEncode_SetPixelFormat(frame, &format)) &&
        SUCCEEDED(IWICBitmapFrameEncode_WriteSource(frame, (IWICBitmapSource *)bitmap, NULL)) &&
        SUCCEEDED(IWICBitmapFrameEncode_Commit(frame)) && SUCCEEDED(IWICBitmapEncoder_Commit(encoder)) &&
        SUCCEEDED(IStream_Seek(stream, (LARGE_INTEGER){ 0 }, STREAM_SEEK_SET, NULL)) &&
        SUCCEEDED(IWICImagingFactory_CreateDecoderFromStream(factory, stream, NULL, WICDecodeMetadataCacheOnDemand, &decoder)) &&
        SUCCEEDED(IWICBitmapDecoder_GetFrame(decoder, 0, &source)) &&
        SUCCEEDED(IWICBitmapFrameDecode_GetSize(source, &width, &height)) && width == WIDTH && height == HEIGHT &&
        SUCCEEDED(IWICImagingFactory_CreateFormatConverter(factory, &converter)) &&
        SUCCEEDED(IWICFormatConverter_Initialize(converter, (IWICBitmapSource *)source, &GUID_WICPixelFormat32bppBGRA,
                                                 WICBitmapDitherTypeNone, NULL, 0, WICBitmapPaletteTypeCustom)) &&
        SUCCEEDED(IWICFormatConverter_CopyPixels(converter, NULL, WIDTH * 4, sizeof again, (BYTE *)again))) {
        difference = 0;
        for (int i = 0; i < WIDTH * HEIGHT; i++)
            for (int shift = 0; shift < 24; shift += 8) {
                int one = abs((int)(pixels[i] >> shift & 0xff) - (int)(again[i] >> shift & 0xff));
                if (one > difference) difference = one;
            }
    }
    if (converter) IWICFormatConverter_Release(converter);
    if (source) IWICBitmapFrameDecode_Release(source);
    if (decoder) IWICBitmapDecoder_Release(decoder);
    if (frame) IWICBitmapFrameEncode_Release(frame);
    if (encoder) IWICBitmapEncoder_Release(encoder);
    if (bitmap) IWICBitmap_Release(bitmap);
    if (kept) *kept = stream;
    else IStream_Release(stream);
    return difference;
}

static void check_gdi_plus(IStream *png, const uint32_t *pixels)
{
    GdiplusStartupInput input = { .GdiplusVersion = 1 };
    ULONG_PTR token;
    GpBitmap *bitmap = NULL, *big = NULL;
    GpGraphics *graphics = NULL;
    ARGB color = 0;

    CHECK(GdiplusStartup(&token, &input, NULL) == Ok);
    IStream_Seek(png, (LARGE_INTEGER){ 0 }, STREAM_SEEK_SET, NULL);
    CHECK(GdipCreateBitmapFromStream(png, &bitmap) == Ok);
    CHECK(GdipBitmapGetPixel(bitmap, 5, 7, &color) == Ok && (color & 0xffffff) == (pixels[7 * WIDTH + 5] & 0xffffff));
    CHECK(GdipCreateBitmapFromScan0(2 * WIDTH, 2 * HEIGHT, 0, PixelFormat32bppARGB, NULL, &big) == Ok);
    CHECK(GdipGetImageGraphicsContext((GpImage *)big, &graphics) == Ok);
    CHECK(GdipSetInterpolationMode(graphics, InterpolationModeNearestNeighbor) == Ok);
    CHECK(GdipDrawImageRectI(graphics, (GpImage *)bitmap, 0, 0, 2 * WIDTH, 2 * HEIGHT) == Ok);
    CHECK(GdipBitmapGetPixel(big, 2 * 20, 2 * 30, &color) == Ok);
    CHECK((color & 0xffffff) == (pixels[30 * WIDTH + 20] & 0xffffff));
    GdipDeleteGraphics(graphics);
    GdipDisposeImage((GpImage *)big);
    GdipDisposeImage((GpImage *)bitmap);
    GdiplusShutdown(token);
}

void test_pictures(void)
{
    uint32_t pixels[WIDTH * HEIGHT];
    IWICImagingFactory *factory = NULL;
    IStream *png = NULL;

    for (int y = 0; y < HEIGHT; y++)
        for (int x = 0; x < WIDTH; x++) pixels[y * WIDTH + x] = 0xff000000u | (x * 4) << 16 | (y * 5) << 8 | (x + y);
    CHECK(SUCCEEDED(CoInitializeEx(NULL, COINIT_MULTITHREADED)));
    CHECK(SUCCEEDED(CoCreateInstance(&CLSID_WICImagingFactory, NULL, CLSCTX_INPROC_SERVER, &IID_IWICImagingFactory, (void **)&factory)));
    if (factory) {
        CHECK(through(factory, &GUID_ContainerFormatPng, pixels, &png) == 0);
        CHECK(through(factory, &GUID_ContainerFormatBmp, pixels, NULL) == 0);
        CHECK(through(factory, &GUID_ContainerFormatTiff, pixels, NULL) == 0);
        int difference = through(factory, &GUID_ContainerFormatJpeg, pixels, NULL);
        CHECK(difference >= 0 && difference < 16);
        if (png) {
            check_gdi_plus(png, pixels);
            IStream_Release(png);
        }
        IWICImagingFactory_Release(factory);
    }
    CoUninitialize();

    struct canvas from = canvas(WIDTH, HEIGHT), to = canvas(2 * WIDTH, 2 * HEIGHT);
    memcpy(from.pixels, pixels, sizeof pixels);
    CHECK(StretchBlt(to.dc, 0, 0, 2 * WIDTH, 2 * HEIGHT, from.dc, 0, 0, WIDTH, HEIGHT, SRCCOPY));
    GdiFlush();
    int wrong = 0;
    for (int y = 0; y < 2 * HEIGHT; y++)
        for (int x = 0; x < 2 * WIDTH; x++)
            wrong += (to.pixels[y * 2 * WIDTH + x] ^ pixels[y / 2 * WIDTH + x / 2]) << 8 != 0;
    CHECK(!wrong);
    PatBlt(from.dc, 0, 0, WIDTH, HEIGHT, WHITENESS);
    PatBlt(to.dc, 0, 0, 2 * WIDTH, 2 * HEIGHT, BLACKNESS);
    CHECK(GdiAlphaBlend(to.dc, 0, 0, WIDTH, HEIGHT, from.dc, 0, 0, WIDTH, HEIGHT, (BLENDFUNCTION){ AC_SRC_OVER, 0, 128, 0 }));
    GdiFlush();
    CHECK((to.pixels[0] & 0xff) >= 127 && (to.pixels[0] & 0xff) <= 129 && !(to.pixels[WIDTH] & 0xffffff));
    drop(&from);
    drop(&to);
}
