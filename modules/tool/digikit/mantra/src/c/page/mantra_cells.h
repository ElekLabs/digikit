/* mantra_cells: the knob cells of the device page: ranges, feels, text and edits. */
#ifndef MANTRA_CELLS_H
#define MANTRA_CELLS_H
#include <dk/ui/controls/focus.h>

#include "track_input.h"

/* The cells in order. A page shows four, so params 3 and 4 are on page 2. */
enum { TRACK_CELL_ON = 0, TRACK_CELL_GENERATOR = 1, TRACK_CELL_PARAM = 2 };
#define TRACK_CELL_TEXT_MAX (GENERATOR_MAX_LABEL + 1u)

typedef struct track_cell_face {
    uint32_t toggle; /* drawn as a switch */
    char label[TRACK_CELL_TEXT_MAX];
    char text[TRACK_CELL_TEXT_MAX];
    int32_t value, min, max; /* a choice counts from 0 */
} track_cell_face;

/* The settings to store for a turned cell, with at most one param value. */
typedef struct page_edit {
    uint32_t on;
    const dk_generator_info *generator;
    uint32_t has_value; /* 1 when a param turned */
    uint32_t param;
    int32_t value;
    uint32_t freeze; /* store off first, then mute only if the store succeeded */
} page_edit;

/* 0 with no track, 2 when the generator is missing. */
uint32_t track_cells_count(const track_input *in);

/* A large range uses the stock encoder role, in words of 256; all else the stepped feel.
 * A length param ends at the track's length, when known. */
void track_cells_fill(const track_input *in, uint32_t index, dk_cell *out);

void track_cells_face(const track_input *in, uint32_t index, track_cell_face *out);

/* Turns cell `index` to `value`. Returns 1 when `out` has something to store.
 * ON to 0 with `func` (FUNC held) is a Freeze, when mantra controls the track.
 * A new generator gives no values, so its stored values stay. */
int track_cells_edit(page_edit *out, const track_input *in, uint32_t index, int32_t value,
                     uint32_t func);

#endif
