/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * Copyright (c) 2026 Spetnaz971
 *
 * Test of dlls/ntdll/unix/pagefile_android.h, run by build_wine.sh on the computer that
 * builds Wine. usage: pagefile_android <empty folder> [<megabytes of its disk>]
 *
 * A game must find what it wrote, find zeros in new memory, and never lose more storage
 * than what it uses. The folder may be on a disk without holes, as exFAT and FAT32.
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

/* Without holes, only the end of the file is given back. */
static int takes( size_t megabytes )
{
    size_t size = disk();
    return pagefile.has_holes ? size == megabytes : size >= megabytes && size <= pagefile.end / MB + 1;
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
    struct stat st;

    check( argc == 2 || argc == 3 );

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
    check( !fstat( pagefile.fd, &st ) && files_in( argv[1] ) == (int)st.st_nlink ); /* nothing is left behind */
    check( is_zero( a, 4 * MB ) );
    fill( a, 4 * MB, 1 );

    /* Reserved first, readable later, as Windows programs do. */
    b = reserve( 16 * MB );
    check( pagefile_back( b, 16 * MB, PROT_NONE ) );
    check( !mprotect( b, 16 * MB, PROT_READ | PROT_WRITE ) );
    fill( b, 16 * MB, 2 );
    check( holds( a, 4 * MB, 1 ) && holds( b, 16 * MB, 2 ) );
    check( pagefile.used == 20 * MB && takes( 20 ) );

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
        check( pagefile.used == (18 - 2 * i) * MB && takes( 18 - 2 * i ) );
    }
    for (size_t i = 0; i < 16 * MB; i += MB)
    {
        size_t at = i / MB;
        if (at < 2 || at == 6 || at == 7 || at >= 14) continue;
        check( holds( b + i, MB, 2 + (uint32_t)(i / 4) * 2654435761u ) );
    }

    /* Used again: zeros, not what was there. */
    check( pagefile_back( b + 6 * MB, 2 * MB, PROT_READ | PROT_WRITE ) && is_zero( b + 6 * MB, 2 * MB ) );
    check( pagefile.has_holes || pagefile.end <= 20 * (off_t)MB );

    /* Over several blocks at once, and memory that is not in the file. */
    pagefile_release( b, 16 * MB );
    munmap( b, 16 * MB );
    check( pagefile.used == 4 * MB && takes( 4 ) && holds( a, 4 * MB, 1 ) );
    pagefile_release( c, 60 * MB );
    pagefile_release( a, 4 * MB );
    munmap( a, 4 * MB );
    munmap( c, 60 * MB );
    check( !pagefile.used && !pagefile.blocks && !pagefile.gaps && !pagefile.end && !disk() );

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

    /* Blocks of every size, taken and given back in any order. */
    {
        struct { char *start; size_t size; uint32_t seed; } blocks[24] = { 0 };
        uint32_t random = 1;

        for (int i = 0; i < 4000; i++)
        {
            int n = (random = random * 1103515245 + 12345) >> 16 & 0x7fff;
            size_t size = (1 + n / 24 % 4) * MB + n / 96 % 4 * 0x1000;
            n %= 24;
            if (blocks[n].start)
            {
                check( holds( blocks[n].start, blocks[n].size, blocks[n].seed ) );
                pagefile_release( blocks[n].start, blocks[n].size );
                munmap( blocks[n].start, blocks[n].size );
                blocks[n].start = NULL;
                continue;
            }
            blocks[n].start = reserve( size );
            blocks[n].size  = size;
            blocks[n].seed  = i;
            pagefile_back( blocks[n].start, size, PROT_READ | PROT_WRITE );
            check( is_zero( blocks[n].start, size ) );
            fill( blocks[n].start, size, i );
        }
        for (int n = 0; n < 24; n++) if (blocks[n].start) pagefile_release( blocks[n].start, blocks[n].size );
        check( !pagefile.used && !pagefile.blocks && !pagefile.gaps && !pagefile.end && !disk() );
    }

    /* On a small disk, argv[2] megabytes: what does not fit stays in memory. */
    if (argc == 3)
    {
        int size = atoi( argv[2] ), count = 0;

        start( 100, 4 * size, argv[1] );
        a = reserve( 2 * size * MB );
        for (int i = 0; i < 2 * size; i += 4)
            count += pagefile_back( a + i * MB, 4 * MB, PROT_READ | PROT_WRITE );
        check( count > size / 8 && count * 4 <= size );
        fill( a, 2 * size * MB, 4 );
        check( !msync( a, count * 4 * MB, MS_SYNC ) && holds( a, 2 * size * MB, 4 ) );
        pagefile_release( a, 2 * size * MB );
        check( !pagefile.used && !disk() );
    }
    printf( "pagefile: OK%s\n", pagefile.has_holes ? "" : ", without holes" );
    return 0;
}
