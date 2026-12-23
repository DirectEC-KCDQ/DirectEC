/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * Copyright (c) 2026 Spetnaz971
 *
 * Test of include/wine/fsync_android.h, run by build_wine.sh on the computer that builds Wine
 *
 * A wake-up that gets lost stops a game for ever. Here, it stops two threads that only wake
 * each other, or leaves a job that nobody does: the test then ends with SIGALRM.
 */

#define _GNU_SOURCE
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>

#include "wine/fsync_android.h"

#define PAIRS    48     /* more threads than bells: some share theirs */
#define ROUNDS   20000
#define TOKENS   200000
#define JOBS     100000
#define SHARED   0x10000
#define LIMIT    120    /* seconds */

static char *shm;
static __thread unsigned int patience;

static struct fsync_object *object( unsigned int index )
{
    return (struct fsync_object *)shm + FSYNC_FIRST_OBJECT + index;
}

static void check( int is_right, const char *what )
{
    if (is_right) return;
    fprintf( stderr, "fsync_android: %s\n", what );
    _exit( 1 );
}

/* An event that one thread takes. */
static void set( struct fsync_object *event )
{
    if (!__atomic_exchange_n( &event->value, 1, __ATOMIC_SEQ_CST )) fsync_ring( shm, event, 1 );
}

static int take( struct fsync_object *event )
{
    int expected = 1;
    return __atomic_compare_exchange_n( &event->value, &expected, 0, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST );
}

/* Waits for any of the events, like fsync_wait_objects(). */
static int wait_any( unsigned int thread, struct fsync_object **events, int count, const struct timespec *end, clockid_t clock )
{
    struct fsync_wait waits[8];
    int i;

    for (;;)
    {
        for (i = 0; i < count; i++)
        {
            if (take( events[i] )) return i;
            waits[i].object = events[i];
            waits[i].value = 0;
        }
        if (fsync_sleep( shm, thread, waits, count, count == 1, end, clock, &patience ) == -1 &&
            errno == ETIMEDOUT) return -1;
    }
}

struct player { unsigned int thread, hears, tells, other; int starts; };

static void *play( void *arg )
{
    const struct player *player = arg;
    struct fsync_object *events[3] = { object( player->other ), object( player->hears ), object( player->other ) };
    int i;

    for (i = 0; i < ROUNDS; i++)
    {
        if (player->starts || i) set( object( player->tells ));
        check( wait_any( player->thread, events, 3, NULL, 0 ) == 1, "woken by an event nobody set" );
    }
    if (!player->starts) set( object( player->tells ));
    return NULL;
}

/* Two processes: one thread of each pair in each of them. */
static void test_pairs(void)
{
    struct timespec start, end;
    pthread_t threads[PAIRS];
    struct player players[PAIRS];
    pid_t child;
    int i, status, side;

    memset( shm, 0, SHARED );
    clock_gettime( CLOCK_MONOTONIC, &start );
    child = fork();
    if (!child) alarm( LIMIT );
    side = !child;
    for (i = 0; i < PAIRS; i++)
    {
        struct player player = { 2 * i + side, 3 * i + side, 3 * i + !side, 3 * i + 2, side };
        players[i] = player;
        check( !pthread_create( &threads[i], NULL, play, &players[i] ), "no thread" );
    }
    for (i = 0; i < PAIRS; i++) pthread_join( threads[i], NULL );
    if (!child) _exit( 0 );
    waitpid( child, &status, 0 );
    check( !status, "the other process failed" );
    clock_gettime( CLOCK_MONOTONIC, &end );
    printf( "fsync_android: %d pairs of threads, %.1f us for a round trip\n", PAIRS,
            ((end.tv_sec - start.tv_sec) * 1e6 + (end.tv_nsec - start.tv_nsec) / 1e3) / ROUNDS );
}

/* Semaphores: whatever is given is taken, whoever waits. */
static int *taken;

static void *give( void *arg )
{
    unsigned int seed = (uintptr_t)arg;
    int i;

    for (i = 0; i < TOKENS; i++)
    {
        struct fsync_object *semaphore = object( rand_r( &seed ) % 16 );
        __atomic_add_fetch( &semaphore->value, 1, __ATOMIC_SEQ_CST );
        fsync_ring( shm, semaphore, 1 );
    }
    return NULL;
}

static void *consume( void *arg )
{
    unsigned int thread = (uintptr_t)arg, first = thread % 4;
    struct fsync_wait waits[5];
    int i, value;

    for (;;)
    {
        for (i = 0; i < 4; i++)
        {
            struct fsync_object *semaphore = object( first + 4 * i );
            value = __atomic_load_n( &semaphore->value, __ATOMIC_SEQ_CST );
            while (value && !__atomic_compare_exchange_n( &semaphore->value, &value, value - 1, 0,
                                                          __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST )) {}
            if (value) break;
            waits[i].object = semaphore;
            waits[i].value = 0;
        }
        if (i < 4)
        {
            __atomic_add_fetch( taken, 1, __ATOMIC_SEQ_CST );
            continue;
        }
        if (__atomic_load_n( &object( 16 )->value, __ATOMIC_SEQ_CST )) return NULL;
        waits[4].object = object( 16 );
        waits[4].value = 0;
        fsync_sleep( shm, thread, waits, 5, 0, NULL, 0, &patience );
    }
}

static void test_semaphores(void)
{
    pthread_t givers[4], takers[16];
    uintptr_t i;

    memset( shm, 0, SHARED );
    taken = &object( 20 )->value;
    for (i = 0; i < 16; i++) check( !pthread_create( &takers[i], NULL, consume, (void *)i ), "no thread" );
    for (i = 0; i < 4; i++) check( !pthread_create( &givers[i], NULL, give, (void *)(i + 1) ), "no thread" );
    for (i = 0; i < 4; i++) pthread_join( givers[i], NULL );
    while (__atomic_load_n( taken, __ATOMIC_SEQ_CST ) != 4 * TOKENS) usleep( 1000 );
    __atomic_store_n( &object( 16 )->value, 1, __ATOMIC_SEQ_CST );
    fsync_ring( shm, object( 16 ), INT_MAX );
    for (i = 0; i < 16; i++) pthread_join( takers[i], NULL );
}

/* Jobs handed to workers, one or several at a time, by a thread that waits for the last one: each
 * of them has to be done, although only as many workers as jobs are woken up. A worker also waits
 * on its own event, now and then, and may then take a job without having been asleep. */
#define WORKERS 6

static void *do_jobs( void *arg )
{
    struct fsync_object *jobs = object( 0 ), *done = object( 1 ), *left = object( 2 );
    struct fsync_object *events[2] = { jobs, object( 3 + (uintptr_t)arg ) };
    unsigned int thread = 100 + (uintptr_t)arg, turn = thread;
    struct fsync_wait waits[2];
    int count, value;

    for (;;)
    {
        value = __atomic_load_n( &jobs->value, __ATOMIC_SEQ_CST );
        while (value > 0 && !__atomic_compare_exchange_n( &jobs->value, &value, value - 1, 0,
                                                          __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST )) {}
        if (value < 0) return NULL;
        if (value)
        {
            if (!(++turn % 64)) usleep( 100 );  /* longer than its patience */
            if (!__atomic_sub_fetch( &left->value, 1, __ATOMIC_SEQ_CST )) set( done );
            continue;
        }
        count = turn++ % 3 ? 1 : 2;
        for (value = 0; value < count; value++)
        {
            waits[value].object = events[value];
            waits[value].value = 0;
        }
        fsync_sleep( shm, thread, waits, count, count == 1, NULL, 0, &patience );
    }
}

static void test_takers(void)
{
    struct fsync_object *jobs = object( 0 ), *done = object( 1 ), *left = object( 2 );
    pthread_t workers[WORKERS];
    struct timespec start, end;
    unsigned int seed = 1;
    int given = 0, rounds = 0;
    uintptr_t i;

    memset( shm, 0, SHARED );
    for (i = 0; i < WORKERS; i++) check( !pthread_create( &workers[i], NULL, do_jobs, (void *)i ), "no thread" );
    clock_gettime( CLOCK_MONOTONIC, &start );
    while (given < JOBS)
    {
        int count = 1 + rand_r( &seed ) % (2 * WORKERS);

        __atomic_store_n( &left->value, count, __ATOMIC_SEQ_CST );
        __atomic_add_fetch( &jobs->value, count, __ATOMIC_SEQ_CST );
        fsync_ring( shm, jobs, count );
        check( !wait_any( 99, &done, 1, NULL, 0 ), "woken by an event nobody set" );
        given += count;
        rounds++;
    }
    clock_gettime( CLOCK_MONOTONIC, &end );
    __atomic_store_n( &jobs->value, -1, __ATOMIC_SEQ_CST );
    fsync_ring( shm, jobs, INT_MAX );
    for (i = 0; i < WORKERS; i++) pthread_join( workers[i], NULL );
    printf( "fsync_android: %d jobs for %d workers, %.1f us for a round\n", given, WORKERS,
            ((end.tv_sec - start.tv_sec) * 1e6 + (end.tv_nsec - start.tv_nsec) / 1e3) / rounds );
}

/* Whoever waits often for a short time stops calling the system, then sleeps again. */
static void test_patience(void)
{
    int memory = 0, sleepers = 0, op = FUTEX_WAIT_BITSET;
    unsigned int patience = 0, most = fsync_patience();
    struct timespec end;
    int i;

    /* The value has already changed: that is the shortest wait, unless something else runs. */
    for (i = 0; i < 1000 && !patience; i++)
        check( fsync_park( &memory, 1, &sleepers, op, NULL, &patience ) == -1 && errno == EAGAIN, "no value" );
    check( patience == most, "short waits teach nothing" );
    check( !fsync_park( &memory, 1, &sleepers, op, NULL, &patience ), "called the system for nothing" );
    for (i = 0; i < 8; i++)
    {
        clock_gettime( CLOCK_MONOTONIC, &end );
        end.tv_nsec += 2000000;
        if (end.tv_nsec >= 1000000000) { end.tv_nsec -= 1000000000; end.tv_sec++; }
        check( fsync_park( &memory, 0, &sleepers, op, &end, &patience ) == -1 && errno == ETIMEDOUT, "no timeout" );
    }
    check( !patience, "long waits teach nothing" );
    check( !sleepers, "someone sleeps for ever" );
}

static void test_timeouts(void)
{
    static const clockid_t clocks[2] = { CLOCK_MONOTONIC, CLOCK_REALTIME };
    struct fsync_object *events[2] = { object( 0 ), object( 1 ) };
    struct timespec end, now;
    int i, count;
    double late;

    memset( shm, 0, SHARED );
    for (i = 0; i < 2; i++)
    {
        for (count = 1; count <= 2; count++)
        {
            clock_gettime( clocks[i], &end );
            end.tv_nsec += 50000000;
            if (end.tv_nsec >= 1000000000) { end.tv_nsec -= 1000000000; end.tv_sec++; }
            check( wait_any( 7, events, count, &end, clocks[i] ) == -1, "woken without a reason" );
            clock_gettime( clocks[i], &now );
            late = (now.tv_sec - end.tv_sec) + (now.tv_nsec - end.tv_nsec) / 1e9;
            check( late >= 0 && late < 5, "wrong duration" );
        }
    }
}

int main(void)
{
    check( sizeof(struct fsync_object) == 32, "wrong size" );
    check( sizeof(struct fsync_bell) <= FSYNC_BELL_SIZE, "wrong size of a bell" );
    shm = mmap( NULL, SHARED, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0 );
    check( shm != MAP_FAILED, "no memory" );
    alarm( LIMIT );
    test_patience();
    test_timeouts();
    test_pairs();
    test_takers();
    test_semaphores();
    printf( "fsync_android: no wake-up was lost\n" );
    return 0;
}
