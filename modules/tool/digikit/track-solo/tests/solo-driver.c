/* Host driver for the policy of the track solo module: the owner `solo`. Aborts on the first failed check. */
#undef NDEBUG
#include <assert.h>
#include <stdint.h>

#include "../src/c/solo.h"

static void nothing_soloed_skips_nothing(void)
{
    solo_init(16);
    assert(solo_skip_mask() == 0);
    solo_clear();
    assert(solo_skip_mask() == 0);
}

static void one_soloed_track_skips_every_other_track(void)
{
    solo_init(16);
    solo_toggle(3);
    assert(solo_skip_mask() == (0xffffu & ~(1u << 3)));
    solo_toggle(3);
    assert(solo_skip_mask() == 0); /* unsoloed: nothing is soloed, so nothing is skipped */
}

static void several_soloed_tracks_play_together(void)
{
    solo_init(16);
    solo_toggle(0);
    solo_toggle(15);
    assert(solo_skip_mask() == (0xffffu & ~(1u | (1u << 15))));
    solo_toggle(0);
    assert(solo_skip_mask() == (0xffffu & ~(1u << 15)));
    solo_clear();
    assert(solo_skip_mask() == 0);
}

static void the_mask_covers_the_tracks_of_the_device(void)
{
    solo_init(12);
    solo_toggle(5);
    assert(solo_skip_mask() == (0xfffu & ~(1u << 5)));
    /* a key past the device's tracks changes nothing */
    solo_toggle(12);
    solo_toggle(15);
    assert(solo_skip_mask() == (0xfffu & ~(1u << 5)));
    /* more tracks than the mask has bits are cut to 16 */
    solo_init(40);
    solo_toggle(16);
    assert(solo_skip_mask() == 0);
    solo_toggle(0);
    assert(solo_skip_mask() == 0xfffeu);
}

static void init_forgets_the_soloed_tracks(void)
{
    solo_init(16);
    solo_toggle(2);
    solo_init(16);
    assert(solo_skip_mask() == 0);
}

int main(void)
{
    nothing_soloed_skips_nothing();
    one_soloed_track_skips_every_other_track();
    several_soloed_tracks_play_together();
    the_mask_covers_the_tracks_of_the_device();
    init_forgets_the_soloed_tracks();
    return 0;
}
