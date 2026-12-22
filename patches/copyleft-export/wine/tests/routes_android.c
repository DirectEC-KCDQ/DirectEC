/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * Copyright (c) 2026 Spetnaz971
 *
 * Test of dlls/nsiproxy.sys/routes_android.h, run by build_wine.sh on the computer that builds Wine
 *
 * Linux shows its routes in /proc/net, which Android hides: every line made without it must
 * be there, and so must every IPv4 route to a network of the computer.
 */

#define _GNU_SOURCE
#include <stdlib.h>

#include "routes_android.h"

#define MAX 256

struct line { char name[IF_NAMESIZE]; unsigned int dst[4], gateway[4], prefix, flags; };

static int read_lines( FILE *file, int family, struct line *lines )
{
    char text[512], dst[33], gateway[33];
    int i, count = 0;

    if (!file)
    {
        fprintf( stderr, "routes_android: no list for family %d\n", family );
        exit( 1 );
    }
    if (family == AF_INET && !fgets( text, sizeof(text), file )) exit( 1 );
    while (count < MAX && fgets( text, sizeof(text), file ))
    {
        struct line *line = &lines[count];
        memset( line, 0, sizeof(*line) );
        if (family == AF_INET)
        {
            if (sscanf( text, "%15s %x %x %x %*u %*u %*x %x", line->name, line->dst, line->gateway,
                        &line->flags, &line->prefix ) != 5) exit( 1 );
        }
        else
        {
            if (sscanf( text, "%32s %x %*s %*x %32s %*x %*x %*x %x %15s", dst, &line->prefix, gateway,
                        &line->flags, line->name ) != 5) exit( 1 );
            for (i = 0; i < 4; i++)
            {
                sscanf( dst + 8 * i, "%8x", &line->dst[i] );
                sscanf( gateway + 8 * i, "%8x", &line->gateway[i] );
            }
        }
        line->flags &= 3;  /* RTF_UP | RTF_GATEWAY */
        count++;
    }
    fclose( file );
    return count;
}

static int has( const struct line *lines, int count, const struct line *line )
{
    int i;
    for (i = 0; i < count; i++) if (!memcmp( &lines[i], line, sizeof(*line) )) return 1;
    return 0;
}

static int check( int family, const char *path )
{
    static struct line ours[MAX], theirs[MAX];
    int our_count = read_lines( open_routes( family ), family, ours );
    int their_count = read_lines( fopen( path, "r" ), family, theirs );
    int i, failed = 0;

    for (i = 0; i < our_count; i++)
    {
        if (has( theirs, their_count, &ours[i] )) continue;
        fprintf( stderr, "routes_android: %s does not show %08x to %s\n", path, ours[i].dst[0], ours[i].name );
        failed = 1;
    }
    for (i = 0; family == AF_INET && i < their_count; i++)
    {
        if (!theirs[i].prefix || !(theirs[i].flags & 1) || has( ours, our_count, &theirs[i] )) continue;
        fprintf( stderr, "routes_android: %08x to %s is missing\n", theirs[i].dst[0], theirs[i].name );
        failed = 1;
    }
    printf( "routes_android: %d routes, %d in %s\n", our_count, their_count, path );
    if (family == AF_INET && !our_count) failed = 1;
    return failed;
}

int main(void)
{
    int failed = check( AF_INET, "/proc/net/route" );
    return failed | check( AF_INET6, "/proc/net/ipv6_route" );
}
