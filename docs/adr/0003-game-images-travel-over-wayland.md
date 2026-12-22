# 3. Game images travel over Wayland

Date: 2026-12-22. Status: accepted, not implemented yet.

## Context

Images rendered by DXVK or VKD3D-Proton must reach SurfaceFlinger without a copy.
Android exposes shareable images as `AHardwareBuffer`, which can only be sent over a
Unix socket with `AHardwareBuffer_sendHandleToUnixSocket`. The first plan used a
separate socket and matched windows by process and object number.

## Decision

The Vulkan loader creates ordinary `wl_buffer` objects through a private protocol
extension. The client passes one end of a socket pair in the request; the
compositor reads the `AHardwareBuffer` from it. Acquire and release fences are file
descriptors in the same extension.

## Consequences

- Ordering with `wl_surface.commit` and lifetime rules come from Wayland itself.
- No guessing of which window an image belongs to.
- The compositor must never block on that socket: a client controls the other end.
- `wayland-server` 0.31.14 was built for aarch64-linux-android without any native
  dependency besides libc.
