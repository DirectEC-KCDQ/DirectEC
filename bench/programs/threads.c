// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Threads and what they wait for: the part of Windows that games use the most.
#include "check.h"
#include <process.h>
#include <stdatomic.h>

static HANDLE start(unsigned(__stdcall *run)(void *), void *argument)
{
    HANDLE thread = (HANDLE)_beginthreadex(NULL, 0, run, argument, 0, NULL);

    CHECK(thread != NULL);
    return thread;
}

static void finish(HANDLE *threads, DWORD count)
{
    CHECK(WaitForMultipleObjects(count, threads, TRUE, 60000) == WAIT_OBJECT_0);
    for (DWORD i = 0; i < count; i++) CloseHandle(threads[i]);
}

enum { WORKERS = 6, ROUNDS = 20000 };

static struct {
    CRITICAL_SECTION section;
    SRWLOCK lock;
    CONDITION_VARIABLE not_empty, not_full;
    HANDLE mutex, semaphore, ping, pong;
    int by_section, by_lock, by_mutex, by_semaphore, queue[16], head, tail;
    atomic_llong sum;
    atomic_int readers;
} shared;

static unsigned __stdcall count_up(void *unused)
{
    for (int i = 0; i < ROUNDS; i++) {
        EnterCriticalSection(&shared.section);
        shared.by_section++;
        LeaveCriticalSection(&shared.section);
        AcquireSRWLockExclusive(&shared.lock);
        shared.by_lock++;
        ReleaseSRWLockExclusive(&shared.lock);
        if (i % 8) continue;
        WaitForSingleObject(shared.mutex, INFINITE);
        shared.by_mutex++;
        ReleaseMutex(shared.mutex);
        WaitForSingleObject(shared.semaphore, INFINITE);
        shared.by_semaphore++;
        ReleaseSemaphore(shared.semaphore, 1, NULL);
    }
    return 0;
}

static unsigned __stdcall answer(void *unused)
{
    for (int i = 0; i < ROUNDS; i++) {
        WaitForSingleObject(shared.ping, INFINITE);
        SetEvent(shared.pong);
    }
    return 0;
}

static unsigned __stdcall produce(void *first)
{
    for (int i = 0; i < ROUNDS; i++) {
        EnterCriticalSection(&shared.section);
        while (shared.tail - shared.head == COUNT(shared.queue))
            SleepConditionVariableCS(&shared.not_full, &shared.section, INFINITE);
        shared.queue[shared.tail++ % COUNT(shared.queue)] = (int)(intptr_t)first + i;
        LeaveCriticalSection(&shared.section);
        WakeConditionVariable(&shared.not_empty);
    }
    return 0;
}

static unsigned __stdcall consume(void *unused)
{
    for (int i = 0; i < ROUNDS; i++) {
        EnterCriticalSection(&shared.section);
        while (shared.tail == shared.head) SleepConditionVariableCS(&shared.not_empty, &shared.section, INFINITE);
        atomic_fetch_add(&shared.sum, shared.queue[shared.head++ % COUNT(shared.queue)]);
        LeaveCriticalSection(&shared.section);
        WakeConditionVariable(&shared.not_full);
    }
    return 0;
}

static BOOL CALLBACK initialise(INIT_ONCE *once, void *counter, void **unused)
{
    Sleep(20);
    return InterlockedIncrement(counter) != 0;
}

static unsigned __stdcall initialise_once(void *counter)
{
    static INIT_ONCE once = INIT_ONCE_STATIC_INIT;

    return !InitOnceExecuteOnce(&once, initialise, counter, NULL);
}

static void CALLBACK work(PTP_CALLBACK_INSTANCE instance, void *counter, PTP_WORK item)
{
    InterlockedIncrement(counter);
}

static __thread int own = 5;
static DWORD slot;

static unsigned __stdcall use_own(void *result)
{
    own += (int)(intptr_t)result;
    TlsSetValue(slot, &own);
    Sleep(10);
    return *(int *)TlsGetValue(slot);
}

void test_threads(void)
{
    HANDLE threads[WORKERS];
    DWORD code;
    LONG counter = 0;

    InitializeCriticalSectionAndSpinCount(&shared.section, 1000);
    InitializeSRWLock(&shared.lock);
    InitializeConditionVariable(&shared.not_empty);
    InitializeConditionVariable(&shared.not_full);
    shared.mutex = CreateMutexA(NULL, FALSE, NULL);
    shared.semaphore = CreateSemaphoreA(NULL, 1, 1, NULL);
    shared.ping = CreateEventA(NULL, FALSE, FALSE, NULL);
    shared.pong = CreateEventA(NULL, FALSE, FALSE, NULL);

    double begin = milliseconds();
    for (int i = 0; i < WORKERS; i++) threads[i] = start(count_up, NULL);
    finish(threads, WORKERS);
    say("  %d threads and four kinds of locks: %.0f ms", WORKERS, milliseconds() - begin);
    CHECK(shared.by_section == WORKERS * ROUNDS && shared.by_lock == WORKERS * ROUNDS);
    CHECK(shared.by_mutex == WORKERS * ROUNDS / 8 && shared.by_semaphore == WORKERS * ROUNDS / 8);

    threads[0] = start(answer, NULL);
    begin = milliseconds();
    for (int i = 0; i < ROUNDS; i++) SignalObjectAndWait(shared.ping, shared.pong, INFINITE, FALSE);
    say("  round trip between two threads: %.2f us", (milliseconds() - begin) * 1000 / ROUNDS);
    finish(threads, 1);

    begin = milliseconds();
    for (int i = 0; i < 3; i++) {
        threads[2 * i] = start(produce, (void *)(intptr_t)(i * ROUNDS));
        threads[2 * i + 1] = start(consume, NULL);
    }
    finish(threads, 6);
    say("  three producers and three consumers: %.0f ms", milliseconds() - begin);
    CHECK(shared.sum == 3ll * ROUNDS * (3ll * ROUNDS - 1) / 2);

    for (int i = 0; i < 4; i++) threads[i] = start(initialise_once, &counter);
    finish(threads, 4);
    CHECK(counter == 1);

    PTP_WORK item = CreateThreadpoolWork(work, &counter, NULL);
    CHECK(item != NULL);
    for (int i = 0; i < 1000; i++) SubmitThreadpoolWork(item);
    WaitForThreadpoolWorkCallbacks(item, FALSE);
    CloseThreadpoolWork(item);
    CHECK(counter == 1001);

    slot = TlsAlloc();
    CHECK(slot != TLS_OUT_OF_INDEXES);
    threads[0] = start(use_own, (void *)1);
    threads[1] = start(use_own, (void *)2);
    CHECK(WaitForMultipleObjects(2, threads, TRUE, 5000) == WAIT_OBJECT_0);
    CHECK(GetExitCodeThread(threads[0], &code) && code == 6);
    CHECK(GetExitCodeThread(threads[1], &code) && code == 7);
    CHECK(own == 5);
    CloseHandle(threads[0]);
    CloseHandle(threads[1]);
}

static unsigned __stdcall abandon(void *mutex)
{
    WaitForSingleObject(mutex, INFINITE);
    return 0;
}

static unsigned __stdcall signal_late(void *event)
{
    Sleep(50);
    SetEvent(event);
    return 0;
}

static void CALLBACK called(ULONG_PTR counter)
{
    ++*(int *)counter;
}

static unsigned __stdcall wait_for_call(void *is_ready)
{
    SetEvent(is_ready);
    CHECK(SleepEx(5000, TRUE) == WAIT_IO_COMPLETION);
    return 0;
}

static unsigned __stdcall spin(void *stop)
{
    while (!atomic_load((atomic_int *)stop)) YieldProcessor();
    return 0;
}

static void *main_fiber;
static int visits;

static void CALLBACK run_fiber(void *step)
{
    for (;;) {
        visits += *(int *)step;
        SwitchToFiber(main_fiber);
    }
}

void test_waits(void)
{
    HANDLE events[MAXIMUM_WAIT_OBJECTS], thread;
    int counter = 0, step = 3;
    atomic_int stop = 0;

    for (size_t i = 0; i < COUNT(events); i++) events[i] = CreateEventA(NULL, i % 2, FALSE, NULL);
    CHECK(WaitForSingleObject(events[0], 0) == WAIT_TIMEOUT);
    double begin = milliseconds();
    CHECK(WaitForMultipleObjects(COUNT(events), events, FALSE, 30) == WAIT_TIMEOUT);
    double elapsed = milliseconds() - begin;
    CHECK(elapsed >= 28 && elapsed < 200);

    SetEvent(events[40]);
    SetEvent(events[41]);
    CHECK(WaitForMultipleObjects(COUNT(events), events, FALSE, 1000) == WAIT_OBJECT_0 + 40);
    // The first one resets itself, the other one does not.
    CHECK(WaitForMultipleObjects(COUNT(events), events, FALSE, 1000) == WAIT_OBJECT_0 + 41);
    CHECK(WaitForMultipleObjects(COUNT(events), events, FALSE, 0) == WAIT_OBJECT_0 + 41);
    ResetEvent(events[41]);
    CHECK(WaitForMultipleObjects(COUNT(events), events, FALSE, 0) == WAIT_TIMEOUT);

    SetEvent(events[0]);
    CHECK(WaitForMultipleObjects(3, events, TRUE, 20) == WAIT_TIMEOUT);
    // Not consumed by a wait that failed.
    CHECK(WaitForSingleObject(events[0], 0) == WAIT_OBJECT_0);
    for (int i = 0; i < 3; i++) SetEvent(events[i]);
    CHECK(WaitForMultipleObjects(3, events, TRUE, 1000) == WAIT_OBJECT_0);
    CHECK(WaitForSingleObject(events[0], 0) == WAIT_TIMEOUT && WaitForSingleObject(events[1], 0) == WAIT_OBJECT_0);

    thread = start(signal_late, events[5]);
    begin = milliseconds();
    CHECK(WaitForMultipleObjects(COUNT(events) - 2, events + 2, FALSE, 5000) == WAIT_OBJECT_0 + 3);
    say("  woken up after %.1f ms instead of 50", milliseconds() - begin);
    CHECK(WaitForSingleObject(thread, 5000) == WAIT_OBJECT_0);
    CloseHandle(thread);

    HANDLE mutex = CreateMutexA(NULL, FALSE, NULL);
    thread = start(abandon, mutex);
    CHECK(WaitForSingleObject(thread, 5000) == WAIT_OBJECT_0);
    CloseHandle(thread);
    CHECK(WaitForSingleObject(mutex, 1000) == WAIT_ABANDONED);
    CHECK(WaitForSingleObject(mutex, 1000) == WAIT_OBJECT_0);
    CHECK(ReleaseMutex(mutex) && ReleaseMutex(mutex));
    CHECK(!ReleaseMutex(mutex) && GetLastError() == ERROR_NOT_OWNER);
    CloseHandle(mutex);

    LARGE_INTEGER due = { .QuadPart = -200000 };
    HANDLE timer = CreateWaitableTimerExW(NULL, NULL, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
    CHECK(timer != NULL);
    begin = milliseconds();
    CHECK(SetWaitableTimer(timer, &due, 5, NULL, NULL, FALSE));
    for (int i = 0; i < 5; i++) CHECK(WaitForSingleObject(timer, 1000) == WAIT_OBJECT_0);
    elapsed = milliseconds() - begin;
    say("  timer of 20 ms, then four of 5 ms: %.2f ms", elapsed);
    CHECK(elapsed >= 38 && elapsed < 120);
    CloseHandle(timer);

    thread = start(wait_for_call, events[0]);
    // A call queued before the thread runs would not wake it up later.
    CHECK(WaitForSingleObject(events[0], 5000) == WAIT_OBJECT_0);
    CHECK(QueueUserAPC(called, thread, (ULONG_PTR)&counter));
    CHECK(WaitForSingleObject(thread, 5000) == WAIT_OBJECT_0 && counter == 1);
    CloseHandle(thread);

    // Garbage collectors stop the threads, and read their registers.
    CONTEXT context = { .ContextFlags = CONTEXT_FULL };
    thread = start(spin, &stop);
    for (int i = 0; i < 100; i++) {
        CHECK(SuspendThread(thread) == 0);
        CHECK(GetThreadContext(thread, &context));
        CHECK(ResumeThread(thread) == 1);
    }
#if defined(__x86_64__)
    CHECK(context.Rip && context.Rsp);
#elif defined(__i386__)
    CHECK(context.Eip && context.Esp);
#endif
    atomic_store(&stop, 1);
    CHECK(WaitForSingleObject(thread, 5000) == WAIT_OBJECT_0);
    CloseHandle(thread);

    main_fiber = ConvertThreadToFiber(NULL);
    void *fiber = CreateFiber(0, run_fiber, &step);
    CHECK(main_fiber && fiber);
    for (int i = 0; i < 1000; i++) SwitchToFiber(fiber);
    CHECK(visits == 3000);
    DeleteFiber(fiber);
    ConvertFiberToThread();

    LONG value = 1, compared = 1;
    CHECK(!WaitOnAddress(&value, &compared, sizeof value, 20) && GetLastError() == ERROR_TIMEOUT);
    compared = 2;
    CHECK(WaitOnAddress(&value, &compared, sizeof value, INFINITE));
    for (size_t i = 0; i < COUNT(events); i++) CloseHandle(events[i]);
}

// Written as x86 programs are: they rely on the order of their writes. ARM64 promises no such
// order, and programs made for it ask for it.
#if defined(__aarch64__) && !defined(__arm64ec__)
#define RAISE(flag, value) __atomic_store_n(&(flag), value, __ATOMIC_RELEASE)
#define SEEN(flag) __atomic_load_n(&(flag), __ATOMIC_ACQUIRE)
#else
#define RAISE(flag, value) (void)((flag) = (value))
#define SEEN(flag) (flag)
#endif

static struct {
    _Alignas(64) volatile int data;
    _Alignas(64) volatile int flag;
    _Alignas(64) atomic_int turn;
} message;

enum { MESSAGES = 300000 };

static unsigned __stdcall send_messages(void *unused)
{
    for (int i = 1; i <= MESSAGES; i++) {
        message.data = i;
        RAISE(message.flag, i);
        while (message.turn != i) YieldProcessor();
    }
    return 0;
}

static unsigned __stdcall receive_messages(void *errors)
{
    for (int i = 1; i <= MESSAGES; i++) {
        while (SEEN(message.flag) != i) YieldProcessor();
        if (message.data != i) ++*(int *)errors;
        message.turn = i;
    }
    return 0;
}

static struct {
    _Alignas(16) LONG64 pair[2];
    volatile LONG sum;
    volatile LONG64 wide;
} atomics;

static unsigned __stdcall use_atomics(void *unused)
{
    for (int i = 0; i < 50000; i++) {
        LONG64 seen = atomics.wide;
        InterlockedIncrement(&atomics.sum);
        while (InterlockedCompareExchange64(&atomics.wide, seen + 0x100000001ll, seen) != seen) seen = atomics.wide;
#if defined(__x86_64__)
        union {
            __int128 whole;
            LONG64 half[2];
        } old = { .half = { atomics.pair[0], atomics.pair[1] } }, new, found;
        for (;; old = found) {
            new.half[0] = old.half[0] + 1;
            new.half[1] = old.half[1] - 1;
            found.whole = __sync_val_compare_and_swap((__int128 *)atomics.pair, old.whole, new.whole);
            if (found.whole == old.whole) break;
        }
#endif
    }
    return 0;
}

void test_ordering(void)
{
    HANDLE threads[4];
    int errors = 0;

    double begin = milliseconds();
    threads[0] = start(send_messages, NULL);
    threads[1] = start(receive_messages, &errors);
    finish(threads, 2);
    say("  %d messages between two threads: %.0f ms, %d out of order", MESSAGES, milliseconds() - begin, errors);
    CHECK(errors == 0);

    for (int i = 0; i < 4; i++) threads[i] = start(use_atomics, NULL);
    finish(threads, 4);
    CHECK(atomics.sum == 200000);
    CHECK(atomics.wide == 200000 * 0x100000001ll);
#if defined(__x86_64__)
    CHECK(atomics.pair[0] == 200000 && atomics.pair[1] == -200000);
#endif

#if HAS_X86
    // An atomic access over the end of a line of the cache, which only x86 allows.
    _Alignas(64) char bytes[128] = { 0 };
    LONG *split = (LONG *)(bytes + 62);
    for (int i = 0; i < 1000; i++) InterlockedIncrement(split);
    LONG result;
    memcpy(&result, split, sizeof result);
    CHECK(result == 1000);
#endif
}
