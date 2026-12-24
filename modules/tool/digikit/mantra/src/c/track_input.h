/* track_input: what a frame or an input of the device page of digikit/mantra is made from: the selected track and what the module knows of it. The page gathers it; the cells, the title and the row of
 * steps read it. */
#ifndef TRACK_INPUT_H
#define TRACK_INPUT_H
#include <stdint.h>

#include "generator.h"
#include "track_settings.h"

typedef struct track_input {
    const dk_generator_info *generators; /* the table, `generator_count` entries */
    uint32_t generator_count;
    int32_t track;                /* the selected track, below 0 for none */
    const track_setting *setting; /* the track's setting; 0 when `track` is below 0 */
    uint32_t taken;               /* 1 when another module owns the track */
    uint32_t length;              /* the track's length in steps, 0 when unknown */
    int32_t
        steps_page; /* the page of 16 steps the trig keys show, from 0; below 0 when the sequencer has none (no row) */
    int32_t
        position; /* the step playing now (0 to length - 1), below 0 when the transport is stopped */
} track_input;

#endif
