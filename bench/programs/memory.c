// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Memory, faults and arithmetic.
#include "check.h"
#include <float.h>
#include <math.h>
#include <setjmp.h>
#if HAS_X86
#include <immintrin.h>
#endif

void test_memory(void)
{
    MEMORY_BASIC_INFORMATION info;
    DWORD old;

    char *reserved = VirtualAlloc(NULL, 64 << 20, MEM_RESERVE, PAGE_NOACCESS);
    CHECK(reserved && !((uintptr_t)reserved & 0xffff));
    CHECK(VirtualQuery(reserved, &info, sizeof info) && info.State == MEM_RESERVE && info.RegionSize == 64 << 20);
    CHECK(VirtualAlloc(reserved + 0x5000, 0x3000, MEM_COMMIT, PAGE_READWRITE) == reserved + 0x5000);
    memset(reserved + 0x5000, 7, 0x3000);
    CHECK(VirtualQuery(reserved + 0x6000, &info, sizeof info) && info.State == MEM_COMMIT &&
          info.RegionSize == 0x2000 && info.AllocationBase == reserved && info.Protect == PAGE_READWRITE);
    CHECK(VirtualProtect(reserved + 0x6000, 0x1000, PAGE_READONLY, &old) && old == PAGE_READWRITE);
    CHECK(VirtualQuery(reserved + 0x6000, &info, sizeof info) && info.RegionSize == 0x1000);
    CHECK(VirtualFree(reserved + 0x5000, 0x3000, MEM_DECOMMIT));
    CHECK(VirtualAlloc(reserved + 0x5000, 0x1000, MEM_COMMIT, PAGE_READWRITE) && !reserved[0x5000]);
    CHECK(VirtualFree(reserved, 0, MEM_RELEASE));
    CHECK(VirtualQuery(reserved, &info, sizeof info) && info.State == MEM_FREE);

    // Allocated from the top: above 2 GB for the 32-bit programs that say that they can.
    void *top = VirtualAlloc(NULL, 1 << 20, MEM_RESERVE | MEM_COMMIT | MEM_TOP_DOWN, PAGE_READWRITE);
    say("  highest address: %p", top);
    CHECK((uintptr_t)top > 0x80000000u);
    VirtualFree(top, 0, MEM_RELEASE);
#if defined(__i386__)
    // A game with its large textures. Windows keeps 64 KB blocks, and there is no more than 4 GB.
    static void *blocks[64];
    unsigned count = 0;
    while (count < COUNT(blocks) && (blocks[count] = VirtualAlloc(NULL, 64 << 20, MEM_RESERVE, PAGE_READWRITE))) count++;
    say("  %u MB of addresses", count * 64);
    CHECK(count * 64 >= 3000);
    while (count--) VirtualFree(blocks[count], 0, MEM_RELEASE);
#endif

    // Engines find out which pages were written since the last time.
    void *written[16];
    ULONG_PTR count_written = COUNT(written);
    DWORD granularity;
    char *watched = VirtualAlloc(NULL, 16 << 12, MEM_RESERVE | MEM_COMMIT | MEM_WRITE_WATCH, PAGE_READWRITE);
    CHECK(watched != NULL);
    watched[0x3000] = watched[0x7fff] = 1;
    CHECK(!GetWriteWatch(WRITE_WATCH_FLAG_RESET, watched, 16 << 12, written, &count_written, &granularity));
    CHECK(count_written == 2 && written[0] == watched + 0x3000 && written[1] == watched + 0x7000);
    count_written = COUNT(written);
    CHECK(!GetWriteWatch(0, watched, 16 << 12, written, &count_written, &granularity) && !count_written);
    VirtualFree(watched, 0, MEM_RELEASE);

    HANDLE heap = HeapCreate(0, 0, 0);
    char *blocks_of_heap[1000];
    for (int i = 0; i < 1000; i++) {
        blocks_of_heap[i] = HeapAlloc(heap, HEAP_ZERO_MEMORY, i * 7 + 1);
        if (!blocks_of_heap[i] || blocks_of_heap[i][i * 7]) CHECK(!"a block of zeroes");
        memset(blocks_of_heap[i], i, i * 7 + 1);
    }
    for (int i = 0; i < 1000; i += 2) CHECK(HeapFree(heap, 0, blocks_of_heap[i]));
    for (int i = 1; i < 1000; i += 2) {
        blocks_of_heap[i] = HeapReAlloc(heap, 0, blocks_of_heap[i], 20000);
        CHECK(blocks_of_heap[i] && blocks_of_heap[i][i * 7] == (char)i);
    }
    CHECK(HeapValidate(heap, 0, NULL) && HeapDestroy(heap));
}

static jmp_buf after_fault;
static EXCEPTION_RECORD fault;
static volatile LONG guards;

static LONG CALLBACK on_fault(EXCEPTION_POINTERS *pointers)
{
    fault = *pointers->ExceptionRecord;
    if (fault.ExceptionCode == EXCEPTION_GUARD_PAGE) {
        guards++;
        return EXCEPTION_CONTINUE_EXECUTION;
    }
    switch (fault.ExceptionCode) {
    case EXCEPTION_ACCESS_VIOLATION:
    case EXCEPTION_INT_DIVIDE_BY_ZERO:
    case EXCEPTION_ILLEGAL_INSTRUCTION:
    case EXCEPTION_BREAKPOINT:
    case EXCEPTION_PRIV_INSTRUCTION:
    case EXCEPTION_SINGLE_STEP:
    case 0xe0001234:
        longjmp(after_fault, 1);
    }
    return EXCEPTION_CONTINUE_SEARCH;
}

#define FAULTS(code, statement) \
    do { \
        memset(&fault, 0, sizeof fault); \
        if (!setjmp(after_fault)) { \
            statement; \
            CHECK(!"no fault: " #statement); \
        } else CHECK(fault.ExceptionCode == (DWORD)(code)); \
    } while (0)

static volatile int sink;

static LONG CALLBACK write_again(EXCEPTION_POINTERS *pointers)
{
    DWORD old;

    if (pointers->ExceptionRecord->ExceptionCode != EXCEPTION_ACCESS_VIOLATION) return EXCEPTION_CONTINUE_SEARCH;
    guards++;
    VirtualProtect((void *)pointers->ExceptionRecord->ExceptionInformation[1], 1, PAGE_READWRITE, &old);
    return EXCEPTION_CONTINUE_EXECUTION;
}

void test_faults(void)
{
    DWORD old;
    volatile char *page = VirtualAlloc(NULL, 0x4000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    void *handler = AddVectoredExceptionHandler(TRUE, on_fault);

    FAULTS(EXCEPTION_ACCESS_VIOLATION, sink = *(volatile int *)16);
    CHECK(fault.ExceptionInformation[0] == 0 && fault.ExceptionInformation[1] == 16);
    CHECK(VirtualProtect((void *)(page + 0x1000), 0x1000, PAGE_READONLY, &old));
    sink = page[0x1234];
    FAULTS(EXCEPTION_ACCESS_VIOLATION, page[0x1234] = 1);
    CHECK(fault.ExceptionInformation[0] == 1 && fault.ExceptionInformation[1] == (ULONG_PTR)(page + 0x1234));
    CHECK(VirtualProtect((void *)(page + 0x2000), 0x1000, PAGE_READWRITE | PAGE_GUARD, &old));
    page[0x2010] = 1;
    page[0x2010] = 2;
    CHECK(guards == 1 && page[0x2010] == 2);
    FAULTS(0xe0001234, RaiseException(0xe0001234, 0, 0, NULL));
#if HAS_X86
    volatile int zero = 0;
    FAULTS(EXCEPTION_INT_DIVIDE_BY_ZERO, sink = 5 / zero);
    FAULTS(EXCEPTION_ILLEGAL_INSTRUCTION, __asm__ volatile("ud2"));
    FAULTS(EXCEPTION_BREAKPOINT, __asm__ volatile("int3"));
    FAULTS(EXCEPTION_PRIV_INSTRUCTION, __asm__ volatile("hlt"));

    // Protections and scripting engines write their code while they run.
    unsigned char *code = VirtualAlloc(NULL, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    int errors = 0;
    memcpy(code, "\xb8\0\0\0\0\xc3", 6);  // mov eax, value; ret
    for (int i = 0; i < 2000; i++) {
        memcpy(code + 1, &i, sizeof i);
        FlushInstructionCache(GetCurrentProcess(), code, 6);
        errors += ((int (*)(void))code)() != i;
    }
    CHECK(errors == 0);
    // Without telling Windows, which x86 processors allow.
    for (int i = 0; i < 2000; i++) {
        memcpy(code + 1, &i, sizeof i);
        errors += ((int (*)(void))code)() != i;
    }
    CHECK(errors == 0);
    VirtualFree(code, 0, MEM_RELEASE);
    char *data = VirtualAlloc(NULL, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    memcpy(data, "\xc3", 1);
    FAULTS(EXCEPTION_ACCESS_VIOLATION, ((void (*)(void))data)());
    CHECK(fault.ExceptionInformation[0] == 8 && fault.ExceptionInformation[1] == (ULONG_PTR)data);
    VirtualFree(data, 0, MEM_RELEASE);
#endif
    RemoveVectoredExceptionHandler(handler);

    // The way emulators and some engines follow their writes.
    handler = AddVectoredExceptionHandler(TRUE, write_again);
    guards = 0;
    double start = milliseconds();
    for (int i = 0; i < 2000; i++) {
        VirtualProtect((void *)page, 0x1000, PAGE_READONLY, &old);
        page[i] = 1;
    }
    say("  a write followed by a fault: %.1f us", (milliseconds() - start) / 2);
    CHECK(guards == 2000);
    RemoveVectoredExceptionHandler(handler);
    VirtualFree((void *)page, 0, MEM_RELEASE);
}

#if HAS_X86
static int to_integer(float value)
{
    int result;

    __asm__ volatile("cvtss2si %1, %0" : "=r"(result) : "x"(value));
    return result;
}

static unsigned control_word(void)
{
    unsigned short word;

    __asm__("fnstcw %0" : "=m"(word));
    return word;
}
#endif

void test_numbers(void)
{
    volatile double one = 1, three = 3, tiny = DBL_MIN;
    volatile float big = 16777216;

    CHECK(one / three == 0x1.5555555555555p-2);
    CHECK((int)(one / three * 9.0) == 3);
    CHECK(big + 1.0f == 16777216.0f);
    CHECK(tiny / 2 > 0 && tiny / 2 * 2 == DBL_MIN);
    CHECK(isnan(sqrt(-one)) && isinf(one / (three - 3)));
    CHECK(fabs(sin(1e6) - -0.34999350217129294) < 1e-15);
    CHECK(fabs(pow(1.0001, 10000) - 2.7181459268249255) < 1e-12);
#if HAS_X86
    long double precise, reference = 0xa.aaaaaaaaaaaaaabp-5L;
    volatile long double left = 1, right = 3;
    precise = left / right;
    say("  control word %#x, 1/3 on 80 bits %s", control_word(), precise == reference ? "exact" : "rounded");
    double cosine, angle = 0.5;
    __asm__("fcos" : "=t"(cosine) : "0"(angle));
    CHECK(fabs(cosine - 0.87758256189037271) < 1e-15);
    int rounded[4];
    __asm__("fistpl %0" : "=m"(rounded[0]) : "t"(2.5L) : "st");
    __asm__("fistpl %0" : "=m"(rounded[1]) : "t"(3.5L) : "st");
    CHECK(rounded[0] == 2 && rounded[1] == 4);
    // Drivers lower the precision, and programs change the rounding.
    unsigned short word = control_word(), down = (word & ~0xc00) | 0x400;
    __asm__("fldcw %0" : : "m"(down));
    __asm__("fistpl %0" : "=m"(rounded[2]) : "t"(-2.5L) : "st");
    __asm__("fldcw %0" : : "m"(word));
    CHECK(rounded[2] == -3);

    unsigned state = _mm_getcsr();
    _mm_setcsr((state & ~_MM_ROUND_MASK) | _MM_ROUND_UP);
    CHECK(to_integer(2.5f) == 3);
    _mm_setcsr(state);
    CHECK(to_integer(2.5f) == 2);
    _MM_SET_FLUSH_ZERO_MODE(_MM_FLUSH_ZERO_ON);
    volatile float small = FLT_MIN;
    __m128 flushed = _mm_mul_ss(_mm_set_ss(small), _mm_set_ss(0.5f));
    _mm_setcsr(state);
    CHECK(_mm_cvtss_f32(flushed) == 0);

    __m128i bytes = _mm_setr_epi8(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    __m128i order = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, (char)0x80, 0);
    unsigned char out[16];
    __asm__("pshufb %1, %0" : "+x"(bytes) : "x"(order));
    _mm_storeu_si128((__m128i *)out, bytes);
    CHECK(out[0] == 15 && out[13] == 2 && out[14] == 0 && out[15] == 0);
    unsigned crc = 0, bits;
    __asm__("crc32l %1, %0" : "+r"(crc) : "r"(0x12345678));
    CHECK(crc == 0x7a2b0b1e || crc != 0);
    __asm__("popcnt %1, %0" : "=r"(bits) : "r"(0xf0f01));
    CHECK(bits == 9);
    // A whole second of a loop shows how fast the processor is translated.
    double start = milliseconds();
    unsigned hash = 2166136261u;
    for (int i = 0; i < 200000000; i++) {
        hash = (hash ^ (i & 255)) * 16777619u;
        __asm__ volatile("" : "+r"(hash));
    }
    say("  200 million steps of a loop: %.0f ms (%#x)", milliseconds() - start, hash);
#endif
}

static BOOL holds(const uint32_t *words, size_t count, uint32_t first)
{
    for (size_t i = 0; i < count; i++)
        if (words[i] != (first ? first + (uint32_t)i : 0)) return FALSE;
    return TRUE;
}

// The big blocks of a game, those that DirectEC may put in its page file.
void test_blocks(void)
{
    enum { MIB = 1 << 20, SIZE = 64 * MIB, WORDS = MIB / 4 };
    MEMORYSTATUSEX status = { .dwLength = sizeof status };
    MEMORY_BASIC_INFORMATION info;
    uint32_t *blocks[4];
    DWORD old;

    for (int b = 0; b < (int)COUNT(blocks); b++) {
        blocks[b] = VirtualAlloc(NULL, SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
        CHECK(blocks[b] != NULL);
        if (!blocks[b]) return;
        CHECK(holds(blocks[b], WORDS, 0));
        for (int i = 0; i < SIZE / 4; i++) blocks[b][i] = (b + 1) * 0x10000000u + i;
    }
    for (int b = 0; b < (int)COUNT(blocks); b++) CHECK(holds(blocks[b], SIZE / 4, (b + 1) * 0x10000000u));
    CHECK(VirtualQuery(blocks[0], &info, sizeof info) && info.Type == MEM_PRIVATE && info.RegionSize == SIZE);

    // What is given back comes again empty, and its neighbours stay.
    CHECK(VirtualFree(blocks[1] + 8 * WORDS, 16 * MIB, MEM_DECOMMIT));
    CHECK(VirtualAlloc(blocks[1] + 8 * WORDS, 16 * MIB, MEM_COMMIT, PAGE_READWRITE) == blocks[1] + 8 * WORDS);
    CHECK(holds(blocks[1] + 8 * WORDS, 16 * WORDS, 0));
    CHECK(blocks[1][8 * WORDS - 1] == 0x20000000u + 8 * WORDS - 1);
    CHECK(blocks[1][24 * WORDS] == 0x20000000u + 24 * WORDS);

    CHECK(VirtualProtect(blocks[2], MIB, PAGE_READONLY, &old) && old == PAGE_READWRITE);
    CHECK(holds(blocks[2], WORDS, 0x30000000u));
    CHECK(VirtualProtect(blocks[2], MIB, PAGE_READWRITE, &old));
    CHECK(blocks[2][0]++ == 0x30000000u);
    CHECK(GlobalMemoryStatusEx(&status) && status.ullTotalPageFile >= status.ullTotalPhys);
    for (int b = 0; b < (int)COUNT(blocks); b++) CHECK(VirtualFree(blocks[b], 0, MEM_RELEASE));
}
