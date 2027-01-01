/* track_reader: reads the state of a track from the sequencer. */
#ifndef TRACK_READER_H
#define TRACK_READER_H
#include <dk/core/module.h>

#include "../generator/step_mask.h"

void track_reader_init(dk_sequencer *seq);

/* The steps the track plays before it repeats, or 0 when unknown now.
 * 16 when the firmware has no track length. */
uint32_t track_reader_length(uint32_t track);

/* 1 and the trigs that are not muted, or 0 when the sequencer cannot give them now. */
int track_reader_trigs(uint32_t track, uint8_t out[GENERATOR_MASK_BYTES]);

/* The current step, or -1 when the transport is stopped or the position is unknown. */
int32_t track_reader_position(uint32_t track);

int track_reader_is_stopped(uint32_t track);

/* The page of 16 steps on the trig keys, or the sequencer's negative error. */
int32_t track_reader_pattern_page(void);

#endif
