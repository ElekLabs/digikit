/* solo: which tracks are soloed. The one owner of the policy of digikit/track-solo; it knows no service. Its state is private to solo.c: change it only through these verbs. */
#ifndef SOLO_H
#define SOLO_H
#include <stdint.h>

/* Start with no track soloed on a device of `tracks` tracks (at most 16: the sequencer's skip mask has 16 bits). */
void solo_init(uint32_t tracks);

/* Solo track `track` (0-based) when it is not soloed, unsolo it when it is. A track the device does not have changes nothing. */
void solo_toggle(uint32_t track);

/* Unsolo every track. */
void solo_clear(void);

/* The tracks the sequencer must skip: every track except the soloed ones; 0 (skip none) when no track is soloed. Bit t is track t. */
uint32_t solo_skip_mask(void);

#endif
