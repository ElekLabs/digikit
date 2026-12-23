/* mantra: the policy of digikit/mantra. It drives the tracks whose settings are on: claims them from the
 * sequencer service, and in each pass of a track publishes the step mask of the next pass, made by the
 * track's generator. One driven_track holds the state of each track; this file joins them to the service
 * and the settings, and answers the page and the queries. */
#ifndef MANTRA_H
#define MANTRA_H
#include <dk/core/module.h>

#include "generator.h"

/* The most masks of one preview (the reply of the page holds this many). */
#define MANTRA_PREVIEW_MAX 32u

/* Opens the settings and sequencer services, reads the device's track count and hears the passes. `init`
 * calls it after it has registered the Workbench side. */
int32_t mantra_start(dk_module_ctx *ctx);

/* Brings the driven tracks in line with the settings: drives the tracks that are on, releases the others,
 * publishes the mask of pass 0 (the first pass of every start, which the service keeps) when a track is
 * claimed and when its settings or its length changed, whether or not the transport runs, and publishes the
 * next pass again when the settings of a heard track changed after it went out (the service replaces a
 * pending mask), so an edit is heard in the next pass. Each driven track asks the service for its length in
 * every call. The module calls it in each UI pass, and a Workbench edit calls it at once.
 *
 * An edit that lands after a pass began but before the module heard of it publishes for a pass that has
 * begun: the service drops that mask as late, and the next pass event publishes from the new settings. The
 * edit is then heard one pass later. */
void mantra_sync(void);

/* The pass callback of the sequencer service: `event` is pass << 4 | track. */
void mantra_on_pass(void *arg, uint32_t event);

/* The tracks driven now, bit t for track t. */
uint32_t mantra_driven(void);

/* The tracks that are on but another module owns: not fought over, tried again in each sync. */
uint32_t mantra_blocked(void);

/* What plays now on `track`: 1, the pass and the step mask in force in it. While the transport is stopped it is the first pass (pass 0 and the first mask), which the next start plays and the trig keys show.
 * 0 and all steps when `track` is not driven or no pass was heard yet. */
int mantra_now(uint32_t track, uint32_t *pass, uint8_t mask[GENERATOR_MASK_BYTES]);

/* The step `track` plays now (0 to its length - 1, as the masks index it; with a step list the position in the list), or -1 while the transport is stopped or the sequencer has none. */
int32_t mantra_position(uint32_t track);

/* The page of 16 steps the firmware's trig keys show, from 0; the sequencer's negative status when it has none. */
int32_t mantra_pattern_page(void);

/* The masks `track` plays from its current pass on. `count` is 1 to MANTRA_PREVIEW_MAX (else DK_E_RANGE). Mask
 * i is written to GENERATOR_MASK_BYTES at `masks` + i * `stride`, for pass `*first` + i:
 *   0  the mask in force (all steps until the claimed track's first pass event, which comes one UI pass
 *      after the claim; then, in pass 0, the first mask, as the service plays it at every start);
 *   1  the one already published for the next pass;
 *   2+ made from the settings now, as the following passes will publish them.
 * `*first` is the pass last heard, 0 before the first. After a transport stop and start the pass numbers begin
 * again: pass 0 takes the first mask, and later passes the ones published for them. `*length` is the
 * track's length, 0 when the service has none (also on the error returns).
 * `*first` is 0 while the transport is stopped (the first pass of a start), and mask 0 is the first mask then.
 * DK_OK; DK_E_NOT_FOUND when the track is off or its generator is gone (all steps play); DK_E_BUSY when the
 * service has no length now. */
int32_t mantra_preview_masks(uint32_t track, uint32_t count, uint32_t *first, uint32_t *length,
                             uint8_t *masks, uint32_t stride);

/* Freeze: mutes the trigs of a driven `track` that its step mask rests (the sequencer service's `dk_sequencer_freeze_rests`; the trigs that play stay) and returns the service's status, 0 when it was done. A track mantra does not drive (off, taken, no such track) is
 * refused with DK_E_NOT_FOUND and no call is made. Call it from the UI task, for a deliberate action of the user. The page calls it right after it turned the track off, while the track is still driven (mantra_sync releases it in a later UI pass); a refusal then leaves the track off with nothing muted. */
int32_t mantra_freeze(uint32_t track);

/* The length of a driven `track` in steps (1 to GENERATOR_MAX_STEPS) as the sequencer gives it now; 0 when the
 * track is not driven or the sequencer has none now. */
uint32_t mantra_length(uint32_t track);

/* The length of any voice `track` in steps, driven or not, as the sequencer gives it now; 0 when the track does not exist or the sequencer has none now. The device page asks it for the selected track. */
uint32_t mantra_track_length(uint32_t track);

/* The number of voice tracks the module reads the settings of (the device's, at most 16). */
uint32_t mantra_track_count(void);

#endif
