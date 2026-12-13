/* mantra: the policy of digikit/mantra. It drives the tracks the lanes name: claims them from the sequencer service, and in each pass of a track computes the step mask of the next pass
 * with the lane's generator and publishes it. The generators, the lanes' settings and the service calls are each behind their own owner; this one joins them. */
#ifndef MANTRA_H
#define MANTRA_H
#include <dk/core/module.h>

#include "generators/generator.h"

/* Start with no track driven on a device of `tracks` voice tracks (at most 16). `seq` is the module's sequencer handle. */
void mantra_init(dk_sequencer *seq, uint32_t tracks);

/* Bring the driven tracks in line with the lanes: drive the tracks a lane names, release the others. Cheap: the module calls it in each UI pass (its tick). */
void mantra_sync(void);

/* Drive `track`: claim it from the service. 0 when driven, else the service's refusal (DK_E_CLAIMED: another module owns it). */
int32_t mantra_drive(uint32_t track);

/* Release `track`: its trigs play as programmed again. */
void mantra_release(uint32_t track);

/* The pass callback of the sequencer service (`dk_sequencer_pass_fn`): `event` is pass << 4 | track. */
void mantra_on_pass(void *arg, uint32_t event);

/* The tracks driven now, bit t for track t. */
uint32_t mantra_driven(void);

/* The step mask in force for `track` in the pass last heard (all steps when the track is not driven or no pass came yet). */
void mantra_mask(uint32_t track, uint8_t out[GENERATOR_MASK_BYTES]);

#endif
