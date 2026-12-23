/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * Copyright (c) 2026 Spetnaz971
 *
 * Test of include/wine/turns_android.h, run by build_wine.sh on the computer that builds Wine
 */

#include <stdio.h>
#include <stdlib.h>

#include "wine/turns_android.h"

#define PER_SECOND 19200000ull  /* the counter of a Snapdragon */
#define US( n ) ((n) * (PER_SECOND / 1000000))

static void check( int is_right, const char *what )
{
    if (is_right) return;
    fprintf( stderr, "turns_android: %s\n", what );
    exit( 1 );
}

/* Turns of 2 microseconds with the given time between them. Returns the first that leads to a
 * rest, 0 if none does. */
static int first_rest( struct turns *turns, uint64_t *now, unsigned int between, int useful_every, int count )
{
    int i;

    for (i = 1; i <= count; i++)
    {
        const uint64_t before = *now;
        *now += US( 2 );
        if (turns_count( turns, before, *now, useful_every && !(i % useful_every), PER_SECOND )) return i;
        *now += US( between );
    }
    return 0;
}

int main(void)
{
    struct turns turns = { 0, 0 };
    uint64_t now = US( 1000 );
    int i;

    i = first_rest( &turns, &now, 1, 0, 1000 );
    check( i > 30 && i < 40, "a thread that does nothing rests after 100 microseconds" );
    for (i = 0; i < 10; i++)
    {
        now += US( 110 );
        turns_rested( &turns, now );
        check( first_rest( &turns, &now, 1, 0, 1 ) == 1, "it goes on resting at each turn" );
    }
    now += US( 60 );
    check( !first_rest( &turns, &now, 1, 0, 30 ), "it has its patience again once it worked" );

    check( !first_rest( &turns, &now, 60, 0, 1000 ), "a thread that works between its turns never rests" );
    check( !first_rest( &turns, &now, 1, 20, 1000 ), "nor one that lets others work" );
    puts( "turns_android: ok" );
    return 0;
}
