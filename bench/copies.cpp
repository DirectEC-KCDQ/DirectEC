// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#define NOMINMAX
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <d3d11_4.h>
#include <vector>
static uint32_t seed = 1;
static uint32_t rnd(uint32_t n) {
    seed ^= seed << 13;
    seed ^= seed >> 17;
    seed ^= seed << 5;
    return n ? seed % n : 0;
}
struct Buf {
    ID3D11Buffer *b;
    std::vector<uint8_t> m;
    int kind;
    bool known;
};
int main(int argc, char **argv) {
    setvbuf(stdout, nullptr, _IONBF, 0);
    int rounds = argc > 1 ? atoi(argv[1]) : 20000;
    seed = argc > 2 ? atoi(argv[2]) : 1;
    ID3D11Device *dev = nullptr;
    ID3D11DeviceContext *ctx = nullptr;
    D3D_FEATURE_LEVEL level;
    HRESULT hr = D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, 0, nullptr, 0,
                                   D3D11_SDK_VERSION, &dev, &level, &ctx);
    if (FAILED(hr)) {
        printf("no device %08lx\n", (long)hr);
        return 2;
    }
    ID3D11DeviceContext *def = nullptr;
    dev->CreateDeferredContext(0, &def);
    const uint32_t sizes[2] = {65536, 4096};
    std::vector<Buf> bufs;
    for (int s = 0; s < 2; s++) {
        for (int kind : {0, 0, 1, 2, 2, 2, 3, 3, 4}) {
            D3D11_BUFFER_DESC d = {};
            d.ByteWidth = sizes[s];
            d.Usage = kind < 2 ? D3D11_USAGE_STAGING : kind == 2 ? D3D11_USAGE_DYNAMIC : D3D11_USAGE_DEFAULT;
            d.CPUAccessFlags = kind == 0   ? D3D11_CPU_ACCESS_READ | D3D11_CPU_ACCESS_WRITE
                               : kind == 1 ? D3D11_CPU_ACCESS_READ
                               : kind == 2 ? D3D11_CPU_ACCESS_WRITE
                                           : 0;
            d.BindFlags = kind == 2 || kind == 3 ? D3D11_BIND_VERTEX_BUFFER
                          : kind == 4            ? D3D11_BIND_UNORDERED_ACCESS
                                                 : 0;
            if (kind == 4) {
                d.MiscFlags = D3D11_RESOURCE_MISC_BUFFER_ALLOW_RAW_VIEWS;
            }
            Buf b;
            b.kind = kind;
            b.known = true;
            b.m.resize(sizes[s]);
            for (auto &x : b.m) {
                x = uint8_t(rnd(256));
            }
            D3D11_SUBRESOURCE_DATA init = {b.m.data(), 0, 0};
            if (FAILED(dev->CreateBuffer(&d, &init, &b.b))) {
                printf("no buffer\n");
                return 2;
            }
            bufs.push_back(b);
        }
    }
    std::vector<ID3D11UnorderedAccessView *> uavs(bufs.size(), nullptr);
    for (size_t i = 0; i < bufs.size(); i++) {
        if (bufs[i].kind == 4) {
            D3D11_UNORDERED_ACCESS_VIEW_DESC v = {};
            v.Format = DXGI_FORMAT_R32_TYPELESS;
            v.ViewDimension = D3D11_UAV_DIMENSION_BUFFER;
            v.Buffer.NumElements = bufs[i].m.size() / 4;
            v.Buffer.Flags = D3D11_BUFFER_UAV_FLAG_RAW;
            dev->CreateUnorderedAccessView(bufs[i].b, &v, &uavs[i]);
        }
    }
    int checks = 0, wrong = 0, ops[11] = {};
    ID3D11Device2 *dev2 = nullptr;
    ID3D11DeviceContext2 *ctx2 = nullptr;
    ID3D11Texture2D *tiled = nullptr;
    std::vector<uint8_t> tile(65536);
    D3D11_FEATURE_DATA_D3D11_OPTIONS1 o1 = {};
    dev->CheckFeatureSupport(D3D11_FEATURE_D3D11_OPTIONS1, &o1, sizeof(o1));
    dev->QueryInterface(IID_PPV_ARGS(&dev2));
    ctx->QueryInterface(IID_PPV_ARGS(&ctx2));
    D3D11_TILED_RESOURCE_COORDINATE origin = {};
    D3D11_TILE_REGION_SIZE one = {1, FALSE, 1, 1, 1};
    if (o1.TiledResourcesTier && dev2 && ctx2) {
        D3D11_BUFFER_DESC pd = {65536, D3D11_USAGE_DEFAULT, 0, 0, D3D11_RESOURCE_MISC_TILE_POOL, 0};
        ID3D11Buffer *pool = nullptr;
        dev->CreateBuffer(&pd, nullptr, &pool);
        D3D11_TEXTURE2D_DESC td = {128,
                                   128,
                                   1,
                                   1,
                                   DXGI_FORMAT_R8G8B8A8_UNORM,
                                   {1, 0},
                                   D3D11_USAGE_DEFAULT,
                                   D3D11_BIND_SHADER_RESOURCE,
                                   0,
                                   D3D11_RESOURCE_MISC_TILED};
        dev->CreateTexture2D(&td, nullptr, &tiled);
        UINT flag = 0, start = 0, count = 1;
        if (tiled) {
            ctx2->UpdateTileMappings(tiled, 1, &origin, &one, pool, 1, &flag, &start, &count, 0);
            ctx2->UpdateTiles(tiled, &origin, &one, tile.data(), 0);
        }
    }
    printf("tiles: %s\n", tiled ? "yes" : "no");
    auto scribble = [&](uint8_t *p, std::vector<uint8_t> &m) {
        for (int k = 0; k < 8; k++) {
            uint32_t o = rnd(m.size() - 64), n = 1 + rnd(64);
            for (uint32_t i = 0; i < n; i++) {
                p[o + i] = m[o + i] = uint8_t(rnd(256));
            }
        }
    };
    for (int r = 0; r < rounds; r++) {
        int half = bufs.size() / 2, base = rnd(2) * half, a = base + rnd(half), c = base + rnd(half);
        Buf &A = bufs[a];
        Buf &C = bufs[c];
        uint32_t n = A.m.size();
        int op = rnd(21);
        if (op < 9 && a != c) {
            if (A.kind != 0) {
                continue;
            }
            ops[0]++;
            ctx->CopyResource(A.b, C.b);
            A.m = C.m;
            D3D11_MAPPED_SUBRESOURCE map;
            if (FAILED(ctx->Map(A.b, 0, D3D11_MAP_READ_WRITE, 0, &map))) {
                printf("map failed\n");
                return 1;
            }
            checks++;
            if (memcmp(map.pData, A.m.data(), n)) {
                wrong++;
                if (wrong < 9) {
                    printf("round %d: contents of %d from %d differ\n", r, a, c);
                }
            }
            scribble((uint8_t *)map.pData, A.m);
            ctx->Unmap(A.b, 0);
            if (rnd(8)) {
                ctx->CopyResource(C.b, A.b);
                C.m = A.m;
            }
            if (!rnd(5)) {
                ctx->Map(A.b, 0, D3D11_MAP_READ_WRITE, 0, &map);
                scribble((uint8_t *)map.pData, A.m);
                ctx->Unmap(A.b, 0);
                for (int again = 1 + rnd(12); again--;) {
                    ctx->CopyResource(C.b, A.b);
                }
                C.m = A.m;
            }
            if (!rnd(6)) {
                Buf &E = bufs[base + rnd(half)];
                if (E.b != A.b) {
                    ctx->CopyResource(E.b, A.b);
                    E.m = A.m;
                }
            }
        } else if (op < 11 && a != c) {
            ops[1]++;
            ctx->CopyResource(A.b, C.b);
            A.m = C.m;
        } else if (op < 13 && a != c) {
            ops[2]++;
            uint32_t o = rnd(n / 4 - 16) * 4, l = 4 + rnd((n - o) / 4) * 4, t = rnd((n - l) / 4 + 1) * 4;
            D3D11_BOX b = {o, 0, 0, o + l, 1, 1};
            ctx->CopySubresourceRegion(A.b, 0, t, 0, 0, C.b, 0, &b);
            memcpy(A.m.data() + t, C.m.data() + o, l);
        } else if (op == 13 && A.kind == 2) {
            ops[3]++;
            D3D11_MAPPED_SUBRESOURCE map;
            ctx->Map(A.b, 0, D3D11_MAP_WRITE_DISCARD, 0, &map);
            for (auto &x : A.m) {
                x = uint8_t(rnd(256));
            }
            memcpy(map.pData, A.m.data(), n);
            ctx->Unmap(A.b, 0);
            if (rnd(2)) {
                ctx->Map(A.b, 0, D3D11_MAP_WRITE_NO_OVERWRITE, 0, &map);
                scribble((uint8_t *)map.pData, A.m);
                ctx->Unmap(A.b, 0);
            }
        } else if (op == 14 && A.kind >= 3) {
            ops[4]++;
            std::vector<uint8_t> d(n);
            for (auto &x : d) {
                x = uint8_t(rnd(256));
            }
            if (rnd(2)) {
                ctx->UpdateSubresource(A.b, 0, nullptr, d.data(), 0, 0);
                A.m = d;
            } else {
                D3D11_BOX b = {256, 0, 0, 1024, 1, 1};
                ctx->UpdateSubresource(A.b, 0, &b, d.data(), 0, 0);
                memcpy(A.m.data() + 256, d.data(), 768);
            }
        } else if (op == 15 && A.kind == 0) {
            ops[5]++;
            D3D11_MAPPED_SUBRESOURCE map;
            UINT f = rnd(3) ? 0 : D3D11_MAP_FLAG_DO_NOT_WAIT;
            hr = ctx->Map(A.b, 0, rnd(2) ? D3D11_MAP_WRITE : D3D11_MAP_READ_WRITE, f, &map);
            if (SUCCEEDED(hr)) {
                checks++;
                if (memcmp(map.pData, A.m.data(), n)) {
                    wrong++;
                    if (wrong < 9) {
                        printf("round %d: write mapping of %d differs\n", r, a);
                    }
                }
                scribble((uint8_t *)map.pData, A.m);
                ctx->Unmap(A.b, 0);
            } else if (hr != DXGI_ERROR_WAS_STILL_DRAWING) {
                printf("map %08lx\n", (long)hr);
                return 1;
            }
        } else if (op == 16 && A.kind < 2) {
            ops[6]++;
            D3D11_MAPPED_SUBRESOURCE map;
            ctx->Map(A.b, 0, D3D11_MAP_READ, 0, &map);
            checks++;
            if (memcmp(map.pData, A.m.data(), n)) {
                wrong++;
                if (wrong < 9) {
                    printf("round %d: read mapping of %d differs\n", r, a);
                }
            }
            ctx->Unmap(A.b, 0);
        } else if (op == 17 && A.kind == 4) {
            ops[7]++;
            UINT v = rnd(0xffffffff), four[4] = {v, v, v, v};
            ctx->ClearUnorderedAccessViewUint(uavs[a], four);
            for (uint32_t i = 0; i < n; i += 4) {
                memcpy(A.m.data() + i, &v, 4);
            }
        } else if (op == 18 && r > rounds / 2 && a != c && !rnd(4)) {
            ops[8]++;
            def->CopyResource(A.b, C.b);
            ID3D11CommandList *l;
            def->FinishCommandList(FALSE, &l);
            if (C.kind == 0 && rnd(2)) {
                D3D11_MAPPED_SUBRESOURCE map;
                ctx->Map(C.b, 0, D3D11_MAP_READ_WRITE, 0, &map);
                scribble((uint8_t *)map.pData, C.m);
                ctx->Unmap(C.b, 0);
            }
            ctx->ExecuteCommandList(l, FALSE);
            l->Release();
            A.m = C.m;
        } else if (op == 20 && tiled && n == 65536 && (A.kind == 0 || A.kind == 3)) {
            ops[10]++;
            if (rnd(3)) {
                ctx2->CopyTiles(tiled, &origin, &one, A.b, 0,
                                D3D11_TILE_COPY_SWIZZLED_TILED_RESOURCE_TO_LINEAR_BUFFER);
                A.m = tile;
            } else {
                ctx2->CopyTiles(tiled, &origin, &one, A.b, 0,
                                D3D11_TILE_COPY_LINEAR_BUFFER_TO_SWIZZLED_TILED_RESOURCE);
                tile = A.m;
            }
            if (A.kind == 0) {
                D3D11_MAPPED_SUBRESOURCE map;
                ctx->Map(A.b, 0, D3D11_MAP_READ_WRITE, 0, &map);
                checks++;
                if (memcmp(map.pData, A.m.data(), n)) {
                    wrong++;
                    if (wrong < 9) {
                        printf("round %d: tile in %d differs\n", r, a);
                    }
                }
                scribble((uint8_t *)map.pData, A.m);
                ctx->Unmap(A.b, 0);
            }
        } else if (op == 19) {
            ops[9]++;
            if (!rnd(4)) {
                ctx->Flush();
            }
        }
    }
    D3D11_MAPPED_SUBRESOURCE map;
    for (size_t i = 0; i < bufs.size(); i++) {
        Buf &S = bufs[i < bufs.size() / 2 ? 2 : bufs.size() / 2 + 2];
        if (S.b == bufs[i].b) {
            continue;
        }
        ctx->CopyResource(S.b, bufs[i].b);
        ctx->Map(S.b, 0, D3D11_MAP_READ, 0, &map);
        checks++;
        if (memcmp(map.pData, bufs[i].m.data(), bufs[i].m.size())) {
            wrong++;
            printf("last contents of %d differ\n", (int)i);
        }
        ctx->Unmap(S.b, 0);
    }
    printf("%d rounds, %d checks, %d wrong; operations", rounds, checks, wrong);
    for (int o : ops) {
        printf(" %d", o);
    }
    printf("\n");
    std::vector<ID3D11Buffer *> fresh;
    std::vector<uint8_t> model[3];
    for (int k = 0; k < 4; k++) {
        D3D11_BUFFER_DESC d = {};
        d.ByteWidth = 262144;
        d.Usage = k ? D3D11_USAGE_DYNAMIC : D3D11_USAGE_STAGING;
        d.BindFlags = k ? D3D11_BIND_VERTEX_BUFFER : 0;
        d.CPUAccessFlags = k ? D3D11_CPU_ACCESS_WRITE : D3D11_CPU_ACCESS_READ | D3D11_CPU_ACCESS_WRITE;
        std::vector<uint8_t> zero(262144, uint8_t(k));
        D3D11_SUBRESOURCE_DATA init = {zero.data(), 0, 0};
        ID3D11Buffer *b;
        dev->CreateBuffer(&d, &init, &b);
        fresh.push_back(b);
        if (k) {
            model[k - 1] = zero;
        }
    }
    LARGE_INTEGER f, t0, t1;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&t0);
    int bad = 0;
    for (int k = 0; k < 3000; k++) {
        int w = k % 3;
        ctx->CopyResource(fresh[0], fresh[1 + w]);
        ctx->Map(fresh[0], 0, D3D11_MAP_READ_WRITE, 0, &map);
        auto p = (uint8_t *)map.pData;
        auto &m = model[w];
        if (p[k * 61 % 262144] != m[k * 61 % 262144] ||
            p[(k - 3) * 87 % 262144 & 262143] != m[(k - 3) * 87 % 262144 & 262143]) {
            bad++;
        }
        p[k * 87 % 262144] = m[k * 87 % 262144] = uint8_t(k * 7);
        ctx->Unmap(fresh[0], 0);
        ctx->CopyResource(fresh[1 + w], fresh[0]);
    }
    QueryPerformanceCounter(&t1);
    printf("read back, edit, send again: %.1f us, %d wrong\n",
           1e6 * (t1.QuadPart - t0.QuadPart) / f.QuadPart / 3000, bad);
    return wrong || bad ? 1 : 0;
}
