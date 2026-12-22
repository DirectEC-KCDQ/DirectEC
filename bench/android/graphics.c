// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// The graphics of a phone, for a machine that has none. Built as `libnativewindow.so`:
//
// - the images that processes share, with the functions of <android/hardware_buffer.h>, are in
//   ordinary memory. Everything else comes from the library of Android, under another name;
// - the Vulkan driver is the software one of Mesa. It knows nothing of Android: what the loader
//   of DirectEC asks from the driver of a phone is done here.
#define _GNU_SOURCE
#define VK_USE_PLATFORM_ANDROID_KHR
#define VK_NO_PROTOTYPES
#include <android/hardware_buffer.h>
#include <dlfcn.h>
#include <errno.h>
#include <link.h>
#include <poll.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <unistd.h>
#include <vulkan/vulkan.h>

#define EXPORT __attribute__((visibility("default")))
#define COUNT(array) (sizeof(array) / sizeof *(array))

// Images

enum {
    // Known to Android, although missing from the header.
    FORMAT_B8G8R8A8 = 5,
    LARGEST_PAGE = 16384,
    // The driver draws in blocks of this side, and keeps room for whole tiles.
    BLOCK = 4,
    TILE = 64,
};

struct AHardwareBuffer {
    atomic_int references;
    int file;
    size_t size;
    void *pixels;
    AHardwareBuffer_Desc desc;
};

static uint32_t pixel_size(uint32_t format)
{
    switch (format) {
    case AHARDWAREBUFFER_FORMAT_R8G8B8A8_UNORM:
    case AHARDWAREBUFFER_FORMAT_R10G10B10A2_UNORM:
    case FORMAT_B8G8R8A8:
        return 4;
    case AHARDWAREBUFFER_FORMAT_R16G16B16A16_FLOAT:
        return 8;
    default:
        return 0;
    }
}

// The driver may write whole tiles, beyond the last line.
static size_t buffer_size(const AHardwareBuffer_Desc *desc)
{
    size_t lines = ((size_t)desc->height + 2 * TILE - 1) / TILE * TILE;
    size_t size = desc->stride * (size_t)pixel_size(desc->format) * lines;

    return (size + LARGEST_PAGE - 1) / LARGEST_PAGE * LARGEST_PAGE;
}

// Takes `file`, even after a failure.
static int open_buffer(const AHardwareBuffer_Desc *desc, int file, AHardwareBuffer **output)
{
    AHardwareBuffer *buffer = calloc(1, sizeof *buffer);

    if (buffer) {
        buffer->references = 1;
        buffer->file = file;
        buffer->desc = *desc;
        buffer->size = buffer_size(desc);
        buffer->pixels = mmap(NULL, buffer->size, PROT_READ | PROT_WRITE, MAP_SHARED, file, 0);
        if (buffer->pixels != MAP_FAILED) {
            *output = buffer;
            return 0;
        }
    }
    free(buffer);
    close(file);
    return -ENOMEM;
}

EXPORT int AHardwareBuffer_isSupported(const AHardwareBuffer_Desc *desc)
{
    return desc->width && desc->height && desc->width <= 16384 && desc->height <= 16384 && desc->layers == 1 &&
           pixel_size(desc->format);
}

EXPORT int AHardwareBuffer_allocate(const AHardwareBuffer_Desc *wanted, AHardwareBuffer **output)
{
    AHardwareBuffer_Desc desc = *wanted;
    int file;

    if (!AHardwareBuffer_isSupported(wanted)) return -EINVAL;
    desc.stride = (desc.width + BLOCK - 1) / BLOCK * BLOCK;
    if ((file = memfd_create("image", MFD_CLOEXEC)) < 0) return -errno;
    if (ftruncate(file, buffer_size(&desc))) {
        int error = errno;
        close(file);
        return -error;
    }
    return open_buffer(&desc, file, output);
}

EXPORT void AHardwareBuffer_acquire(AHardwareBuffer *buffer)
{
    buffer->references++;
}

EXPORT void AHardwareBuffer_release(AHardwareBuffer *buffer)
{
    if (--buffer->references) return;
    munmap(buffer->pixels, buffer->size);
    close(buffer->file);
    free(buffer);
}

EXPORT void AHardwareBuffer_describe(const AHardwareBuffer *buffer, AHardwareBuffer_Desc *desc)
{
    *desc = buffer->desc;
}

EXPORT int AHardwareBuffer_lock(AHardwareBuffer *buffer, uint64_t usage, int32_t fence, const ARect *area, void **address)
{
    const uint64_t processor = AHARDWAREBUFFER_USAGE_CPU_READ_MASK | AHARDWAREBUFFER_USAGE_CPU_WRITE_MASK;

    (void)area;
    if (fence >= 0) {
        poll(&(struct pollfd){ fence, POLLIN }, 1, -1);
        close(fence);
    }
    // Android refuses what was not announced by the allocation.
    if (!(usage & processor) || (usage & processor & ~buffer->desc.usage)) return -EINVAL;
    *address = buffer->pixels;
    return 0;
}

EXPORT int AHardwareBuffer_unlock(AHardwareBuffer *buffer, int32_t *fence)
{
    (void)buffer;
    if (fence) *fence = -1;
    return 0;
}

EXPORT int AHardwareBuffer_sendHandleToUnixSocket(const AHardwareBuffer *buffer, int socket)
{
    union {
        struct cmsghdr header;
        char bytes[CMSG_SPACE(sizeof(int))];
    } control = { .header = { CMSG_LEN(sizeof(int)), SOL_SOCKET, SCM_RIGHTS } };
    struct iovec content = { (void *)&buffer->desc, sizeof buffer->desc };
    struct msghdr message = {
        .msg_iov = &content,
        .msg_iovlen = 1,
        .msg_control = &control,
        .msg_controllen = sizeof control,
    };

    memcpy(CMSG_DATA(&control.header), &buffer->file, sizeof(int));
    return sendmsg(socket, &message, MSG_NOSIGNAL) < 0 ? -errno : 0;
}

EXPORT int AHardwareBuffer_recvHandleFromUnixSocket(int socket, AHardwareBuffer **output)
{
    AHardwareBuffer_Desc desc;
    union {
        struct cmsghdr header;
        char bytes[CMSG_SPACE(sizeof(int))];
    } control;
    struct iovec content = { &desc, sizeof desc };
    struct msghdr message = {
        .msg_iov = &content,
        .msg_iovlen = 1,
        .msg_control = &control,
        .msg_controllen = sizeof control,
    };
    ssize_t size = recvmsg(socket, &message, MSG_CMSG_CLOEXEC);
    struct cmsghdr *header;
    int file;

    if (size < 0) return -errno;
    header = CMSG_FIRSTHDR(&message);
    if (!header || header->cmsg_type != SCM_RIGHTS || header->cmsg_len != CMSG_LEN(sizeof(int))) return -EINVAL;
    memcpy(&file, CMSG_DATA(header), sizeof file);
    if (size != sizeof desc || !AHardwareBuffer_isSupported(&desc)) {
        close(file);
        return -EINVAL;
    }
    return open_buffer(&desc, file, output);
}

// Driver

#define DRIVER "/data/data/com.termux/files/usr/lib/libvulkan_lvp.so"
#define SHARING VK_ANDROID_EXTERNAL_MEMORY_ANDROID_HARDWARE_BUFFER_EXTENSION_NAME

#define GLOBAL(X) \
    X(CreateInstance) \
    X(EnumerateInstanceExtensionProperties)
#define INSTANCE(X) \
    X(CreateDevice) \
    X(EnumerateDeviceExtensionProperties) \
    X(GetDeviceProcAddr) \
    X(GetPhysicalDeviceImageFormatProperties2)
#define DEVICE(X) \
    X(AllocateMemory) \
    X(CreateFence) \
    X(CreateImage) \
    X(CreateSemaphore) \
    X(DestroyDevice) \
    X(DestroyFence) \
    X(FreeMemory) \
    X(GetDeviceQueue) \
    X(GetImageMemoryRequirements) \
    X(GetImageSubresourceLayout) \
    X(GetMemoryHostPointerPropertiesEXT) \
    X(GetSemaphoreFdKHR) \
    X(ImportFenceFdKHR) \
    X(ImportSemaphoreFdKHR) \
    X(QueueBindSparse) \
    X(QueueSubmit) \
    X(QueueSubmit2) \
    X(QueueWaitIdle) \
    X(WaitForFences)

// The functions of Mesa. They are the same for every device.
static struct {
    PFN_vkGetInstanceProcAddr GetInstanceProcAddr;
#define MEMBER(name) PFN_vk##name name;
    GLOBAL(MEMBER) INSTANCE(MEMBER) DEVICE(MEMBER)
#undef MEMBER
} next;

// Devices with one of their queues, and imported memory with its image. Few of each.
struct Pair {
    struct Pair *following;
    uint64_t key;
    void *value;
};
static struct Pair *queues, *imports;
static pthread_mutex_t pairs_lock = PTHREAD_MUTEX_INITIALIZER;
// Programs do not expect the driver to use their queues.
static pthread_mutex_t queue_lock = PTHREAD_MUTEX_INITIALIZER;

static void add(struct Pair **list, uint64_t key, void *value)
{
    struct Pair *pair = malloc(sizeof *pair);

    pthread_mutex_lock(&pairs_lock);
    *pair = (struct Pair){ *list, key, value };
    *list = pair;
    pthread_mutex_unlock(&pairs_lock);
}

static void *find(struct Pair **list, uint64_t key, int is_removed)
{
    void *value = NULL;

    pthread_mutex_lock(&pairs_lock);
    for (struct Pair **at = list; *at; at = &(*at)->following) {
        struct Pair *pair = *at;
        if (pair->key != key) continue;
        value = pair->value;
        if (is_removed) {
            *at = pair->following;
            free(pair);
        }
        break;
    }
    pthread_mutex_unlock(&pairs_lock);
    return value;
}

// The structure of this type in a chain.
static void *chained(const void *chain, VkStructureType type)
{
    VkBaseOutStructure *item = (VkBaseOutStructure *)chain;

    while (item && item->sType != type) item = item->pNext;
    return item;
}

// A type that no driver knows, hence ignores.
#define IGNORED VK_STRUCTURE_TYPE_MAX_ENUM

static VkResult give(const VkExtensionProperties *list, uint32_t available, uint32_t *count, VkExtensionProperties *output)
{
    uint32_t written = available < *count ? available : *count;

    if (!output) {
        *count = available;
        return VK_SUCCESS;
    }
    memcpy(output, list, written * sizeof *list);
    *count = written;
    return written < available ? VK_INCOMPLETE : VK_SUCCESS;
}

// Phones leave windows to Android.
static uint32_t without_windows(VkExtensionProperties *list, uint32_t count)
{
    uint32_t kept = 0;

    for (uint32_t i = 0; i < count; i++)
        if (!strstr(list[i].extensionName, "surface") && !strstr(list[i].extensionName, "swapchain")) list[kept++] = list[i];
    return kept;
}

static VkResult VKAPI_CALL EnumerateInstanceExtensionProperties(const char *layer, uint32_t *count, VkExtensionProperties *output)
{
    VkExtensionProperties list[256];
    uint32_t available = COUNT(list);
    VkResult result = next.EnumerateInstanceExtensionProperties(layer, &available, list);

    return result ? result : give(list, without_windows(list, available), count, output);
}

static VkResult VKAPI_CALL EnumerateDeviceExtensionProperties(VkPhysicalDevice physical, const char *layer, uint32_t *count,
                                                              VkExtensionProperties *output)
{
    VkExtensionProperties list[512];
    uint32_t available = COUNT(list) - 1;
    VkResult result = next.EnumerateDeviceExtensionProperties(physical, layer, &available, list);

    if (result) return result;
    available = without_windows(list, available);
    list[available++] = (VkExtensionProperties){ SHARING, VK_ANDROID_EXTERNAL_MEMORY_ANDROID_HARDWARE_BUFFER_SPEC_VERSION };
    return give(list, available, count, output);
}

static VkResult VKAPI_CALL CreateInstance(const VkInstanceCreateInfo *info, const VkAllocationCallbacks *allocator,
                                          VkInstance *instance)
{
    VkResult result = next.CreateInstance(info, allocator, instance);

    if (result) return result;
    // An instance of an older version knows fewer of them.
#define LOAD(name) \
    { \
        PFN_vk##name function = (PFN_vk##name)next.GetInstanceProcAddr(*instance, "vk" #name); \
        if (function) next.name = function; \
    }
    INSTANCE(LOAD)
#undef LOAD
    return VK_SUCCESS;
}

static VkResult VKAPI_CALL CreateDevice(VkPhysicalDevice physical, const VkDeviceCreateInfo *wanted,
                                        const VkAllocationCallbacks *allocator, VkDevice *device)
{
    VkDeviceCreateInfo info = *wanted;
    const char **names = calloc(info.enabledExtensionCount + 1, sizeof *names);
    VkQueue queue;
    VkResult result;

    info.enabledExtensionCount = 0;
    for (uint32_t i = 0; i < wanted->enabledExtensionCount; i++) {
        const char *name = wanted->ppEnabledExtensionNames[i];
        if (strcmp(name, SHARING) && strcmp(name, VK_EXT_EXTERNAL_MEMORY_HOST_EXTENSION_NAME))
            names[info.enabledExtensionCount++] = name;
    }
    names[info.enabledExtensionCount++] = VK_EXT_EXTERNAL_MEMORY_HOST_EXTENSION_NAME;
    info.ppEnabledExtensionNames = names;
    result = next.CreateDevice(physical, &info, allocator, device);
    free(names);
    if (result) return result;
#define LOAD(name) \
    { \
        PFN_vk##name function = (PFN_vk##name)next.GetDeviceProcAddr(*device, "vk" #name); \
        if (function) next.name = function; \
    }
    DEVICE(LOAD)
#undef LOAD
    next.GetDeviceQueue(*device, info.pQueueCreateInfos->queueFamilyIndex, 0, &queue);
    add(&queues, (uint64_t)*device, queue);
    return VK_SUCCESS;
}

static void VKAPI_CALL DestroyDevice(VkDevice device, const VkAllocationCallbacks *allocator)
{
    if (device) find(&queues, (uint64_t)device, 1);
    next.DestroyDevice(device, allocator);
}

static VkResult VKAPI_CALL GetPhysicalDeviceImageFormatProperties2(VkPhysicalDevice physical,
                                                                   const VkPhysicalDeviceImageFormatInfo2 *info,
                                                                   VkImageFormatProperties2 *properties)
{
    VkPhysicalDeviceExternalImageFormatInfo *external =
        chained(info->pNext, VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_IMAGE_FORMAT_INFO);
    VkAndroidHardwareBufferUsageANDROID *usage =
        chained(properties->pNext, VK_STRUCTURE_TYPE_ANDROID_HARDWARE_BUFFER_USAGE_ANDROID);
    VkResult result;

    if (!external || external->handleType != VK_EXTERNAL_MEMORY_HANDLE_TYPE_ANDROID_HARDWARE_BUFFER_BIT_ANDROID)
        return next.GetPhysicalDeviceImageFormatProperties2(physical, info, properties);
    external->sType = IGNORED;
    result = next.GetPhysicalDeviceImageFormatProperties2(physical, info, properties);
    external->sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_IMAGE_FORMAT_INFO;
    // The processor draws.
    if (usage)
        usage->androidHardwareBufferUsage = AHARDWAREBUFFER_USAGE_CPU_READ_OFTEN | AHARDWAREBUFFER_USAGE_CPU_WRITE_OFTEN |
                                            AHARDWAREBUFFER_USAGE_GPU_SAMPLED_IMAGE | AHARDWAREBUFFER_USAGE_GPU_COLOR_OUTPUT;
    return result;
}

static VkResult VKAPI_CALL CreateImage(VkDevice device, const VkImageCreateInfo *info, const VkAllocationCallbacks *allocator,
                                       VkImage *image)
{
    VkExternalMemoryImageCreateInfo *external = chained(info->pNext, VK_STRUCTURE_TYPE_EXTERNAL_MEMORY_IMAGE_CREATE_INFO);
    VkResult result;

    if (!external || external->handleTypes != VK_EXTERNAL_MEMORY_HANDLE_TYPE_ANDROID_HARDWARE_BUFFER_BIT_ANDROID)
        return next.CreateImage(device, info, allocator, image);
    external->sType = IGNORED;
    result = next.CreateImage(device, info, allocator, image);
    external->sType = VK_STRUCTURE_TYPE_EXTERNAL_MEMORY_IMAGE_CREATE_INFO;
    return result;
}

static VkResult VKAPI_CALL GetAndroidHardwareBufferPropertiesANDROID(VkDevice device, const AHardwareBuffer *buffer,
                                                                     VkAndroidHardwareBufferPropertiesANDROID *properties)
{
    VkMemoryHostPointerPropertiesEXT host = { VK_STRUCTURE_TYPE_MEMORY_HOST_POINTER_PROPERTIES_EXT };
    VkResult result = next.GetMemoryHostPointerPropertiesEXT(device, VK_EXTERNAL_MEMORY_HANDLE_TYPE_HOST_ALLOCATION_BIT_EXT,
                                                             buffer->pixels, &host);

    properties->allocationSize = buffer->size;
    properties->memoryTypeBits = host.memoryTypeBits;
    return result;
}

// Whether the image has its lines where the display reads them.
static int fits(VkDevice device, const VkMemoryAllocateInfo *info, const AHardwareBuffer *buffer)
{
    VkMemoryDedicatedAllocateInfo *dedicated = chained(info->pNext, VK_STRUCTURE_TYPE_MEMORY_DEDICATED_ALLOCATE_INFO);
    VkImageSubresource whole = { VK_IMAGE_ASPECT_COLOR_BIT };
    VkSubresourceLayout layout;
    VkMemoryRequirements needed;
    size_t line = (size_t)buffer->desc.stride * pixel_size(buffer->desc.format);

    if (!dedicated || !dedicated->image) return 1;
    next.GetImageSubresourceLayout(device, dedicated->image, &whole, &layout);
    next.GetImageMemoryRequirements(device, dedicated->image, &needed);
    if (!layout.offset && layout.rowPitch == line && needed.size <= buffer->size) return 1;
    fprintf(stderr, "bench driver: lines of %zu bytes and %zu in all, instead of %zu and %zu\n", (size_t)layout.rowPitch,
            (size_t)needed.size, line, buffer->size);
    return 0;
}

static VkResult VKAPI_CALL AllocateMemory(VkDevice device, const VkMemoryAllocateInfo *info,
                                          const VkAllocationCallbacks *allocator, VkDeviceMemory *memory)
{
    VkImportAndroidHardwareBufferInfoANDROID *import =
        chained(info->pNext, VK_STRUCTURE_TYPE_IMPORT_ANDROID_HARDWARE_BUFFER_INFO_ANDROID);
    VkImportMemoryHostPointerInfoEXT host = { VK_STRUCTURE_TYPE_IMPORT_MEMORY_HOST_POINTER_INFO_EXT };
    VkMemoryAllocateInfo with_host = *info;
    VkResult result;

    if (!import) return next.AllocateMemory(device, info, allocator, memory);
    if (!fits(device, info, import->buffer)) return VK_ERROR_INVALID_EXTERNAL_HANDLE;
    host.pNext = info->pNext;
    host.handleType = VK_EXTERNAL_MEMORY_HANDLE_TYPE_HOST_ALLOCATION_BIT_EXT;
    host.pHostPointer = import->buffer->pixels;
    with_host.pNext = &host;
    import->sType = IGNORED;
    result = next.AllocateMemory(device, &with_host, allocator, memory);
    import->sType = VK_STRUCTURE_TYPE_IMPORT_ANDROID_HARDWARE_BUFFER_INFO_ANDROID;
    if (result) return result;
    AHardwareBuffer_acquire(import->buffer);
    add(&imports, (uint64_t)*memory, import->buffer);
    return VK_SUCCESS;
}

static void VKAPI_CALL FreeMemory(VkDevice device, VkDeviceMemory memory, const VkAllocationCallbacks *allocator)
{
    AHardwareBuffer *buffer = memory ? find(&imports, (uint64_t)memory, 1) : NULL;

    next.FreeMemory(device, memory, allocator);
    if (buffer) AHardwareBuffer_release(buffer);
}

static VkResult VKAPI_CALL CreateSemaphore(VkDevice device, const VkSemaphoreCreateInfo *info,
                                           const VkAllocationCallbacks *allocator, VkSemaphore *semaphore)
{
    VkExportSemaphoreCreateInfo *export = chained(info->pNext, VK_STRUCTURE_TYPE_EXPORT_SEMAPHORE_CREATE_INFO);
    VkResult result;

    if (!export || export->handleTypes != VK_EXTERNAL_SEMAPHORE_HANDLE_TYPE_SYNC_FD_BIT)
        return next.CreateSemaphore(device, info, allocator, semaphore);
    export->sType = IGNORED;
    result = next.CreateSemaphore(device, info, allocator, semaphore);
    export->sType = VK_STRUCTURE_TYPE_EXPORT_SEMAPHORE_CREATE_INFO;
    return result;
}

// Work without content, only for its semaphores and its fence.
static VkResult submit(VkDevice device, VkSemaphore wait, VkSemaphore signal, VkFence fence)
{
    VkPipelineStageFlags stage = VK_PIPELINE_STAGE_ALL_COMMANDS_BIT;
    VkSubmitInfo info = {
        .sType = VK_STRUCTURE_TYPE_SUBMIT_INFO,
        .waitSemaphoreCount = wait != VK_NULL_HANDLE,
        .pWaitSemaphores = &wait,
        .pWaitDstStageMask = &stage,
        .signalSemaphoreCount = signal != VK_NULL_HANDLE,
        .pSignalSemaphores = &signal,
    };
    VkQueue queue = find(&queues, (uint64_t)device, 0);
    VkResult result;

    pthread_mutex_lock(&queue_lock);
    result = next.QueueSubmit(queue, 1, &info, fence);
    pthread_mutex_unlock(&queue_lock);
    return result;
}

// There are no sync files here: the work is over when this returns -1, which means just that.
static VkResult VKAPI_CALL GetSemaphoreFdKHR(VkDevice device, const VkSemaphoreGetFdInfoKHR *info, int *file)
{
    VkFenceCreateInfo create = { VK_STRUCTURE_TYPE_FENCE_CREATE_INFO };
    VkFence fence;
    VkResult result;

    if (info->handleType != VK_EXTERNAL_SEMAPHORE_HANDLE_TYPE_SYNC_FD_BIT) return next.GetSemaphoreFdKHR(device, info, file);
    if ((result = next.CreateFence(device, &create, NULL, &fence))) return result;
    result = submit(device, info->semaphore, VK_NULL_HANDLE, fence);
    if (!result) result = next.WaitForFences(device, 1, &fence, VK_TRUE, UINT64_MAX);
    next.DestroyFence(device, fence, NULL);
    *file = -1;
    return result;
}

static void wait_for(int file)
{
    if (file < 0) return;
    poll(&(struct pollfd){ file, POLLIN }, 1, -1);
    close(file);
}

static VkResult VKAPI_CALL ImportSemaphoreFdKHR(VkDevice device, const VkImportSemaphoreFdInfoKHR *info)
{
    if (info->handleType != VK_EXTERNAL_SEMAPHORE_HANDLE_TYPE_SYNC_FD_BIT) return next.ImportSemaphoreFdKHR(device, info);
    wait_for(info->fd);
    return submit(device, VK_NULL_HANDLE, info->semaphore, VK_NULL_HANDLE);
}

static VkResult VKAPI_CALL ImportFenceFdKHR(VkDevice device, const VkImportFenceFdInfoKHR *info)
{
    if (info->handleType != VK_EXTERNAL_FENCE_HANDLE_TYPE_SYNC_FD_BIT) return next.ImportFenceFdKHR(device, info);
    wait_for(info->fd);
    return submit(device, VK_NULL_HANDLE, VK_NULL_HANDLE, info->fence);
}

#define ON_QUEUE(name, parameters, arguments) \
    static VkResult VKAPI_CALL name parameters \
    { \
        VkResult result; \
        pthread_mutex_lock(&queue_lock); \
        result = next.name arguments; \
        pthread_mutex_unlock(&queue_lock); \
        return result; \
    }
ON_QUEUE(QueueSubmit, (VkQueue queue, uint32_t count, const VkSubmitInfo *infos, VkFence fence), (queue, count, infos, fence))
ON_QUEUE(QueueSubmit2, (VkQueue queue, uint32_t count, const VkSubmitInfo2 *infos, VkFence fence), (queue, count, infos, fence))
ON_QUEUE(QueueBindSparse, (VkQueue queue, uint32_t count, const VkBindSparseInfo *infos, VkFence fence),
         (queue, count, infos, fence))
ON_QUEUE(QueueWaitIdle, (VkQueue queue), (queue))

static PFN_vkVoidFunction VKAPI_CALL GetDeviceProcAddr(VkDevice device, const char *name);
PFN_vkVoidFunction VKAPI_CALL vk_icdGetInstanceProcAddr(VkInstance instance, const char *name);

static const struct {
    const char *name;
    PFN_vkVoidFunction function;
} functions[] = {
#define NAMED(name, function) { "vk" #name, (PFN_vkVoidFunction)function }
#define OURS(name) NAMED(name, name)
    NAMED(GetInstanceProcAddr, vk_icdGetInstanceProcAddr),
    NAMED(GetPhysicalDeviceImageFormatProperties2KHR, GetPhysicalDeviceImageFormatProperties2),
    NAMED(QueueSubmit2KHR, QueueSubmit2),
    OURS(AllocateMemory),
    OURS(CreateDevice),
    OURS(CreateImage),
    OURS(CreateInstance),
    OURS(CreateSemaphore),
    OURS(DestroyDevice),
    OURS(EnumerateDeviceExtensionProperties),
    OURS(EnumerateInstanceExtensionProperties),
    OURS(FreeMemory),
    OURS(GetAndroidHardwareBufferPropertiesANDROID),
    OURS(GetDeviceProcAddr),
    OURS(GetPhysicalDeviceImageFormatProperties2),
    OURS(GetSemaphoreFdKHR),
    OURS(ImportFenceFdKHR),
    OURS(ImportSemaphoreFdKHR),
    OURS(QueueBindSparse),
    OURS(QueueSubmit),
    OURS(QueueSubmit2),
    OURS(QueueWaitIdle),
};

static PFN_vkVoidFunction own(const char *name)
{
    for (size_t i = 0; i < COUNT(functions); i++)
        if (!strcmp(functions[i].name, name)) return functions[i].function;
    return NULL;
}

static PFN_vkVoidFunction VKAPI_CALL GetDeviceProcAddr(VkDevice device, const char *name)
{
    PFN_vkVoidFunction function = own(name);

    return function ? function : next.GetDeviceProcAddr(device, name);
}

static int ignore_signal(int number, const struct sigaction *action, struct sigaction *old)
{
    (void)number;
    (void)action;
    if (old) *old = (struct sigaction){ .sa_handler = SIG_DFL };
    return 0;
}

// This build of the driver takes SIGUSR2 to end its threads. Wine needs it.
static int leave_signals(struct dl_phdr_info *module, size_t size, void *address)
{
    const ElfW(Dyn) *item = NULL;
    const ElfW(Sym) *symbols = NULL;
    const ElfW(Rela) *slots = NULL;
    const char *names = NULL;
    size_t count = 0, page = getpagesize();
    int is_driver = 0;

    (void)size;
    for (int i = 0; i < module->dlpi_phnum; i++) {
        const ElfW(Phdr) *part = &module->dlpi_phdr[i];
        if (part->p_type == PT_DYNAMIC) item = (void *)(module->dlpi_addr + part->p_vaddr);
        if (part->p_type == PT_LOAD && (uintptr_t)address - module->dlpi_addr - part->p_vaddr < part->p_memsz) is_driver = 1;
    }
    if (!is_driver || !item) return 0;
    for (; item->d_tag != DT_NULL; item++) {
        const void *place = (void *)(module->dlpi_addr + item->d_un.d_ptr);
        if (item->d_tag == DT_SYMTAB) symbols = place;
        if (item->d_tag == DT_STRTAB) names = place;
        if (item->d_tag == DT_JMPREL) slots = place;
        if (item->d_tag == DT_PLTRELSZ) count = item->d_un.d_val / sizeof *slots;
    }
    for (size_t i = 0; i < count; i++) {
        void **slot = (void **)(module->dlpi_addr + slots[i].r_offset);
        if (strcmp(names + symbols[ELF64_R_SYM(slots[i].r_info)].st_name, "sigaction")) continue;
        if (mprotect((void *)((uintptr_t)slot / page * page), page, PROT_READ | PROT_WRITE)) return 1;
        *slot = (void *)ignore_signal;
    }
    return 1;
}

static void open_driver(void)
{
    void *library = dlopen(DRIVER, RTLD_NOW | RTLD_LOCAL);

    if (library) next.GetInstanceProcAddr = (PFN_vkGetInstanceProcAddr)dlsym(library, "vk_icdGetInstanceProcAddr");
    if (next.GetInstanceProcAddr) dl_iterate_phdr(leave_signals, (void *)next.GetInstanceProcAddr);
    if (!next.GetInstanceProcAddr) {
        fprintf(stderr, "bench driver: %s\n", dlerror());
        return;
    }
#define LOAD(name) next.name = (PFN_vk##name)next.GetInstanceProcAddr(NULL, "vk" #name);
    GLOBAL(LOAD)
#undef LOAD
}

EXPORT PFN_vkVoidFunction VKAPI_CALL vk_icdGetInstanceProcAddr(VkInstance instance, const char *name)
{
    static pthread_once_t once = PTHREAD_ONCE_INIT;
    PFN_vkVoidFunction function = own(name);

    pthread_once(&once, open_driver);
    if (!next.GetInstanceProcAddr) return NULL;
    return function ? function : next.GetInstanceProcAddr(instance, name);
}
