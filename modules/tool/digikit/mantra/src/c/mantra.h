/* mantra: keeps each track in line with its settings.
 * The device page and the queries read the state of the tracks here. */
#ifndef MANTRA_H
#define MANTRA_H
#include <dk/core/module.h>

#include "generator/step_mask.h"

/* Opens the files, settings and sequencer services, asks for pass events and for a reading of
 * the saved scripts. */
int32_t mantra_start(dk_module_ctx *ctx);

/* Claims the tracks that are on, releases the others, and updates their steps.
 * An edit just after a pass starts plays one pass later, as the sequencer drops late steps. */
void mantra_sync(void);

/* The module's tick: reads saved scripts and syncs. A sync starts a script when none runs. */
void mantra_tick(void);

/* The tracks mantra controls, bit t for track t. */
uint32_t mantra_active_tracks(void);

/* The tracks that are on but that another module has. */
uint32_t mantra_taken_tracks(void);

/* The steps that play now on `track`; pass 0 while the transport is stopped.
 * Returns 0 and all steps when mantra does not control the track or no pass started. */
int mantra_current_steps(uint32_t track, uint32_t *pass, uint8_t mask[GENERATOR_MASK_BYTES]);

/* The hash of the script that made the current steps of `track`, or 0. */
uint32_t mantra_current_script(uint32_t track);

/* The current step of `track`, or -1 when the transport is stopped or the position is unknown. */
int32_t mantra_position(uint32_t track);

/* The page of 16 steps on the trig keys, from 0, or the sequencer's negative error. */
int32_t mantra_pattern_page(void);

/* Freeze: mutes the trigs of `track` that do not play. UI task, for a user action only.
 * Returns the sequencer's status, or DK_E_NOT_FOUND for a track mantra does not control. */
int32_t mantra_freeze(uint32_t track);

/* The length in steps of a voice track; 0 for a bad track or when unknown. */
uint32_t mantra_voice_track_length(uint32_t track);

/* 1 and the trigs of a voice track that are not muted; 0 for a bad track or when unknown. */
int mantra_voice_track_trigs(uint32_t track, uint8_t out[GENERATOR_MASK_BYTES]);

/* The device's voice tracks, at most 16. */
uint32_t mantra_voice_track_count(void);

#endif
