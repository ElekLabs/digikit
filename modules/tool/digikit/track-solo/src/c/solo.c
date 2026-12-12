#include "solo.h"

#define MAX_TRACKS 16u

static uint32_t tracks; /* the device's track count, at most MAX_TRACKS */
static uint32_t soloed; /* bit t: track t is soloed */

void solo_init(uint32_t count)
{
    tracks = count < MAX_TRACKS ? count : MAX_TRACKS;
    soloed = 0;
}

void solo_toggle(uint32_t track)
{
    if (track < tracks)
        soloed ^= 1u << track;
}

void solo_clear(void)
{
    soloed = 0;
}

uint32_t solo_skip_mask(void)
{
    if (soloed == 0)
        return 0;
    return ((1u << tracks) - 1u) & ~soloed;
}
