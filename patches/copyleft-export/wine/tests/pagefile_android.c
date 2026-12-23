/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * Copyright (c) 2026 Spetnaz971
 *
 * Test of dlls/ntdll/unix/pagefile_android.h, run by build_wine.sh on the computer that
 * builds Wine. usage: pagefile_android <empty folder>
 *
 * A game must find what it wrote, find zeros in new memory, and never lose more storage
 * than what it uses.
 */

#define _GNU_SOURCE
#include <dirent.h>
#include <stdint.h>
#include <sys/stat.h>

#include "pagefile_android.h"

#define MB ((size_t)1 << 20)

#define check(condition) do { if (!(condition)) { \
    printf( "pagefile: line %d: %s\n", __LINE__, #condition ); exit( 1 ); } } while (0)

static char *reserve( size_t size )
{
    char *start = mmap( NULL, size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0 );
    check( start != MAP_FAILED );
    return start;
}

static void fill( char *start, size_t size, uint32_t seed )
{
    uint32_t *value = (uint32_t *)start;
    for (size_t i = 0; i < size / 4; i++) value[i] = seed + (uint32_t)i * 2654435761u;
}

static int holds( const char *start, size_t size, uint32_t seed )
{
    const uint32_t *value = (const uint32_t *)start;
    for (size_t i = 0; i < size / 4; i++) if (value[i] != seed + (uint32_t)i * 2654435761u) return 0;
    return 1;
}

static int is_zero( const char *start, size_t size )
{
    for (size_t i = 0; i < size; i++) if (start[i]) return 0;
    return 1;
}

/* What the file takes on the disk, in megabytes. */
static size_t disk(void)
{
    struct stat st;
    check( !fsync( pagefile.fd ) && !fstat( pagefile.fd, &st ) );
    return (size_t)st.st_blocks * 512 / MB;
}

static int files_in( const char *folder )
{
    DIR *dir = opendir( folder );
    int count = -2;  /* . and .. */
    check( dir );
    while (readdir( dir )) count++;
    closedir( dir );
    return count;
}

static void start( int percent, int megabytes, const char *folder )
{
    char value[4096];
    check( !pagefile.used && !pagefile.blocks );
    if (pagefile.state == 1) close( pagefile.fd );
    pagefile = (struct pagefile){ 0, -1 };
    snprintf( value, sizeof(value), "%d;%d;%s", percent, megabytes, folder );
    setenv( "DIRECTEC_PAGEFILE", value, 1 );
}

int main( int argc, char **argv )
{
    char *a, *b, *c;

    check( argc == 2 );

    /* Without a page file, nothing changes. */
    a = reserve( 4 * MB );
    check( !pagefile_size() && !pagefile_back( a, 4 * MB, PROT_READ | PROT_WRITE ) );
    pagefile_release( a, 4 * MB );

    /* A folder that does not exist, then a phone with enough memory. */
    start( 100, 64, "/nowhere" );
    check( pagefile_size() == 64 * MB && !pagefile_back( a, 4 * MB, PROT_READ | PROT_WRITE ) );
    start( 0, 64, argv[1] );
    check( !pagefile_back( a, 4 * MB, PROT_READ | PROT_WRITE ) );

    start( 100, 64, argv[1] );
    check( !pagefile_back( a, MB / 2, PROT_READ | PROT_WRITE ) );                   /* too small */
    check( !pagefile_back( a, 2 * MB, PROT_READ | PROT_WRITE | PROT_EXEC ) );       /* code */
    check( !pagefile_back( a + 16, 2 * MB, PROT_READ | PROT_WRITE ) );              /* not a page */
    check( pagefile_back( a, 4 * MB, PROT_READ | PROT_WRITE ) );
    check( files_in( argv[1] ) == 0 );                                              /* nothing is left behind */
    check( is_zero( a, 4 * MB ) );
    fill( a, 4 * MB, 1 );

    /* Reserved first, readable later, as Windows programs do. */
    b = reserve( 16 * MB );
    check( pagefile_back( b, 16 * MB, PROT_NONE ) );
    check( !mprotect( b, 16 * MB, PROT_READ | PROT_WRITE ) );
    fill( b, 16 * MB, 2 );
    check( holds( a, 4 * MB, 1 ) && holds( b, 16 * MB, 2 ) );
    check( pagefile.used == 20 * MB && disk() == 20 );

    /* Over the limit. */
    c = reserve( 60 * MB );
    check( !pagefile_back( c, 60 * MB, PROT_READ | PROT_WRITE ) );
    fill( c, 60 * MB, 3 );
    check( holds( c, 60 * MB, 3 ) );

    /* The middle, the start, then the end of a block: the rest keeps its content. */
    for (int i = 0; i < 3; i++)
    {
        static const int where[] = { 6, 0, 14 };
        char *part = b + where[i] * MB;
        pagefile_release( part, 2 * MB );
        check( mmap( part, 2 * MB, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED, -1, 0 ) == part );
        check( is_zero( part, 2 * MB ) );
        check( pagefile.used == (18 - 2 * i) * MB && disk() == (size_t)(18 - 2 * i) );
    }
    for (size_t i = 0; i < 16 * MB; i += MB)
    {
        size_t at = i / MB;
        if (at < 2 || at == 6 || at == 7 || at >= 14) continue;
        check( holds( b + i, MB, 2 + (uint32_t)(i / 4) * 2654435761u ) );
    }

    /* Used again: zeros, not what was there. */
    check( pagefile_back( b + 6 * MB, 2 * MB, PROT_READ | PROT_WRITE ) && is_zero( b + 6 * MB, 2 * MB ) );

    /* Over several blocks at once, and memory that is not in the file. */
    pagefile_release( b, 16 * MB );
    munmap( b, 16 * MB );
    check( pagefile.used == 4 * MB && disk() == 4 && holds( a, 4 * MB, 1 ) );
    pagefile_release( c, 60 * MB );
    pagefile_release( a, 4 * MB );
    munmap( a, 4 * MB );
    munmap( c, 60 * MB );
    check( !pagefile.used && !pagefile.blocks && !pagefile.end && !disk() );

    /* A game that takes and gives back memory for a long time. */
    for (int i = 0; i < 2000; i++)
    {
        a = reserve( 8 * MB );
        check( pagefile_back( a, 8 * MB, PROT_READ | PROT_WRITE ) );
        a[i * 4096 % (8 * MB)] = 1;
        pagefile_release( a, 8 * MB );
        munmap( a, 8 * MB );
    }
    check( !pagefile.used && !disk() );
    printf( "pagefile: OK\n" );
    return 0;
}
