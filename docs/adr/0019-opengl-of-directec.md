# 19. EGL25, the OpenGL of DirectEC

Date: 2026-12-26. Status: accepted.

## Context

Old games of Windows, and some made with XNA, draw with OpenGL. A phone only has OpenGL ES, and
Wine found no driver.

## Decision

- EGL25 is the EGL of Mesa with Zink, its OpenGL on Vulkan, built for Android by
  `tools/build_opengl.sh`. It starts without a DRM device, and opens the Vulkan loader of DirectEC:
  the limit of images, the counter and Opti'FrameGen work as they do for Direct3D.
- The build refuses a library that lacks one of the 44 functions of EGL 1.5, as Khronos publishes
  them.
- It is a component. A phone without it runs every other game.
- The EGL of McNopper was looked at. It draws through GLX or WGL, which a phone does not have.

## Consequences

- OpenGL 4.6 where the driver of Vulkan allows it.
