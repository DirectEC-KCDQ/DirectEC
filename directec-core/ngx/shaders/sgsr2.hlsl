// Copyright (c) 2024, Qualcomm Innovation Center, Inc. All rights reserved.
// SPDX-License-Identifier: BSD-3-Clause

#define ROOT "RootConstants(num32BitConstants=32, b0), " \
    "DescriptorTable(SRV(t0, numDescriptors=4), UAV(u0, numDescriptors=2)), " \
    "StaticSampler(s0, filter=FILTER_MIN_MAG_LINEAR_MIP_POINT, addressU=TEXTURE_ADDRESS_CLAMP, " \
    "addressV=TEXTURE_ADDRESS_CLAMP, addressW=TEXTURE_ADDRESS_CLAMP)"

cbuffer Params : register(b0) {
    uint2 render_size;
    uint2 display_size;
    float2 jitter;
    float2 motion_scale;
    float2 motion_jitter;
    uint2 color_base;
    uint2 depth_base;
    uint2 motion_base;
    uint2 output_base;
    float2 motion_density;
    float exposure;
    float least_lerp;
    uint flags;
    uint3 unused;
};

static const uint DEPTH_INVERTED = 1;
static const uint HAS_EXPOSURE = 2;
static const uint RESET = 4;

SamplerState linear_clamp : register(s0);

#ifdef CONVERT
Texture2D<float4> color_map : register(t0);
Texture2D<float> depth_map : register(t1);
Texture2D<float2> motion_map : register(t2);
Texture2D<float> exposure_map : register(t3);
RWTexture2D<float4> motion_out : register(u0);
RWTexture2D<uint> ycocg_out : register(u1);

float depth_at(int2 at) {
    float depth = depth_map.Load(int3(depth_base + clamp(at, int2(0, 0), int2(render_size) - 1), 0));
    return (flags & DEPTH_INVERTED) ? -depth : depth;
}

[RootSignature(ROOT)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= render_size)) return;
    int2 at = int2(id.xy);
    float d[16];
    [unroll] for (int i = 0; i < 16; i++) d[i] = depth_at(at + int2(i % 4 - 1, i / 4 - 1));
    float center = min(min(d[5], d[6]), min(d[9], d[10]));
    float first = min(min(d[0], d[1]), min(d[4], d[5]));
    float second = min(min(d[2], d[3]), min(d[6], d[7]));
    float third = min(min(d[8], d[9]), min(d[12], d[13]));
    float fourth = min(min(d[10], d[11]), min(d[14], d[15]));

    float far = (flags & DEPTH_INVERTED) ? -center : 1.0 - center;
    float clip = 0.0;
    if (far > 1.0e-05) {
        float apart = 1.37e-05 * 0.6 * length(float2(render_size)) * far;
        float4 gaps = abs(center - float4(first, second, third, fourth)) + 1.19e-07;
        clip = saturate(1.0 - 0.25 * dot(saturate(apart / gaps), 1.0));
    }

    int nearest = 5;
    [unroll] for (int y = 0; y < 3; y++)
        [unroll] for (int x = 0; x < 3; x++)
            if (d[y * 4 + x] < d[nearest]) nearest = y * 4 + x;
    int2 closest = clamp(at + int2(nearest % 4 - 1, nearest / 4 - 1), int2(0, 0), int2(render_size) - 1);
    int2 texel = int2((float2(closest) + 0.5) * motion_density);
    float2 moved = motion_map.Load(int3(motion_base + texel, 0)) * motion_scale + motion_jitter;
    float2 motion = -2.0 * moved;

    float knee = exposure;
    if (flags & HAS_EXPOSURE) knee /= max(exposure_map.Load(int3(0, 0, 0)), 1.0e-05);
    knee = clamp(knee, 1.0e-04, 1.0e+04);
    float3 color = max(color_map.Load(int3(color_base + at, 0)).rgb, 0.0);
    float brightest = max(max(color.r, color.g), color.b) + knee;
    color /= brightest;
    float3 ycocg;
    ycocg.x = 0.25 * (color.r + 2.0 * color.g + color.b);
    ycocg.y = saturate(0.5 * color.r + 0.5 - 0.5 * color.b);
    ycocg.z = saturate(ycocg.x + ycocg.y - color.r);
    ycocg_out[id.xy] = (uint(ycocg.x * 2047.5) << 21) | (uint(ycocg.y * 2047.5) << 10) | uint(ycocg.z * 1023.5);
    motion_out[id.xy] = float4(motion, clip, knee);
}
#endif

#ifdef UPSCALE
Texture2D<float4> history_map : register(t0);
Texture2D<float4> motion_map : register(t1);
Texture2D<uint> ycocg_map : register(t2);
RWTexture2D<float4> image_out : register(u0);
RWTexture2D<float4> history_out : register(u1);

float lanczos(float base) {
    float y = base - 1.0;
    float y2 = y * y;
    return (0.75 * y + y2) * y2;
}

float3 color_at(int2 at) {
    uint packed = ycocg_map.Load(int3(clamp(at, int2(0, 0), int2(render_size) - 1), 0));
    return float3(
        float(packed >> 21) / 2047.5,
        float((packed >> 10) & 2047) / 2047.5 - 0.5,
        float(packed & 1023) / 1023.5 - 0.5);
}

float3 remembered(float2 at, float2 size) {
    float2 place = at * size;
    float2 middle = floor(place - 0.5) + 0.5;
    float2 t = place - middle;
    float2 w0 = t * (-0.5 + t * (1.0 - 0.5 * t));
    float2 w1 = 1.0 + t * t * (-2.5 + 1.5 * t);
    float2 w2 = t * (0.5 + t * (2.0 - 1.5 * t));
    float2 w3 = t * t * (-0.5 + 0.5 * t);
    float2 w12 = w1 + w2;
    float2 p0 = (middle - 1.0) / size;
    float2 p12 = (middle + w2 / w12) / size;
    float2 p3 = (middle + 2.0) / size;
    float4 sum = 0.0;
    sum += float4(history_map.SampleLevel(linear_clamp, float2(p12.x, p0.y), 0.0).rgb, 1.0) * (w12.x * w0.y);
    sum += float4(history_map.SampleLevel(linear_clamp, float2(p0.x, p12.y), 0.0).rgb, 1.0) * (w0.x * w12.y);
    sum += float4(history_map.SampleLevel(linear_clamp, p12, 0.0).rgb, 1.0) * (w12.x * w12.y);
    sum += float4(history_map.SampleLevel(linear_clamp, float2(p3.x, p12.y), 0.0).rgb, 1.0) * (w3.x * w12.y);
    sum += float4(history_map.SampleLevel(linear_clamp, float2(p12.x, p3.y), 0.0).rgb, 1.0) * (w12.x * w3.y);
    return sum.rgb / sum.a;
}

[RootSignature(ROOT)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= display_size)) return;
    float2 render = float2(render_size);
    float2 display = float2(display_size);
    float2 ratio = display / render;
    float widest = min(ratio.x, 1.99);
    float scale_factor = min(20.0, pow(abs(ratio.x * ratio.y), 3.0));
    float2 place = (float2(id.xy) + 0.5) / display;
    float2 shaken = saturate(place + jitter / render);
    int2 pixel = min(int2(shaken * render), int2(render_size) - 1);

    float2 whole;
    motion_map.GetDimensions(whole.x, whole.y);
    float2 inside = clamp(shaken * render, 0.5, render - 0.5) / whole;
    float4 found = motion_map.SampleLevel(linear_clamp, inside, 0.0);
    float2 motion = found.xy;
    float clip = found.z;
    float knee = found.w;
    float2 before = place - 0.5 * motion;
    bool is_new = any(before < 0.0) || any(before > 1.0) || (flags & RESET);
    float3 history = remembered(saturate(before), display);
    float weight = is_new ? 1.0 : 0.0;

    float kernel_factor = saturate(weight + (is_new ? 1.0 : 0.0));
    float bias_most = widest - widest * kernel_factor;
    float bias_least = max(1.0, 0.3 + 0.3 * bias_most);
    float kernel_bias = 0.5 * lerp(bias_most, bias_least, max(0.25 * clip, kernel_factor));
    kernel_bias *= kernel_bias;
    float length_moved = length(motion * display);
    float curve = lerp(-2.0, -3.0, saturate(length_moved * 0.02));

    float2 away = float2(pixel) + 0.5 - jitter - place * render;
    float4 made = 0.0;
    float3 mean = 0.0;
    float3 spread = 0.0;
    float total = 0.0;
    float3 lowest = 1.0e+09;
    float3 highest = -1.0e+09;
    [unroll] for (int y = -1; y <= 1; y++) {
        [unroll] for (int x = -1; x <= 1; x++) {
            float3 color = color_at(pixel + int2(x, y));
            float2 offset = away + float2(x, y);
            float square = dot(offset, offset);
            float share = lanczos(saturate(square * kernel_bias));
            made += float4(color * share, share);
            float box = exp(square * curve);
            lowest = min(lowest, color);
            highest = max(highest, color);
            mean += color * box;
            spread += color * color * box;
            total += box;
        }
    }
    mean /= total;
    spread = sqrt(abs(spread / total - mean * mean));
    made.w = abs(made.w) < 1.0e-05 ? 1.0e-05 : made.w;
    made.xyz = clamp(made.xyz / made.w, lowest - 0.05, highest + 0.05);
    made.w /= 3.0;

    float update = (1.0 - weight) * (1.0 - clip);
    update = min(update, lerp(update, made.w * 10.0, saturate(10.0 * length_moved)));
    update = min(update, lerp(update, made.w, saturate(0.05 * length_moved)));
    float box_size = lerp(scale_factor, 1.0, max(clip, saturate(0.05 * length_moved)));
    highest = min(highest, mean + spread * box_size);
    lowest = max(lowest, mean - spread * box_size);

    float3 clamped = clamp(history, lowest, highest);
    float start = (abs(motion.x) + abs(motion.y)) > 1.0e-06 ? 0.0 : least_lerp;
    float kept = any(lowest > history) || any(history > highest) ? start : 1.0;
    float3 old = lerp(clamped, history, kept);
    update = lerp(min(update, 0.1), update, kept);
    float alpha = saturate(made.w / max(1.192e-07, update + made.w) + (is_new ? 1.0 : 0.0));
    float3 result = lerp(old, made.xyz, alpha);
    history_out[id.xy] = float4(result, 0.0);

    float x_z = result.x - result.z;
    float3 color = saturate(float3(x_z + result.y, result.x + result.z, x_z - result.y));
    float brightest = max(max(color.r, color.g), color.b);
    image_out[output_base + id.xy] = float4(color * knee / (1.0 + 600.0 / 65504.0 - brightest), 1.0);
}
#endif
