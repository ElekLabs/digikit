/* mantra_cells: the knob cells of a track's page. The one place that says which cells there are, their ranges and their feels, what each shows and what a new value of one stores. Pure: no state, no
 * settings and no SDK behaviour; the page (mantra_page.c) gives the cells to `dk_focus`, which turns them. */
#ifndef MANTRA_CELLS_H
#define MANTRA_CELLS_H
#include <dk/ui/controls/focus.h>

#include "track_input.h"

/* The cells in order: ON, the generator, then the generator's parameters. A page of the focus is four of them, one per encoder A to D: the third and fourth parameters are A and B of the second page. */
enum { TRACK_CELL_ON = 0, TRACK_CELL_GENERATOR = 1, TRACK_CELL_PARAM = 2 };
#define TRACK_CELL_TEXT_MAX (GENERATOR_MAX_LABEL + 1u)

/* What a cell shows. */
typedef struct track_cell_face {
    uint32_t toggle; /* an on/off cell: drawn as a switch, the value is 0 or 1 */
    char label[TRACK_CELL_TEXT_MAX];
    char text[TRACK_CELL_TEXT_MAX]; /* the value: a number, or the choice's label */
    int32_t value, min, max;        /* what the knob picture shows; a choice counts from 0 */
} track_cell_face;

/* What a new value stores: on or off, the generator and, for a parameter, that one value (as `track_settings_set_param` takes it; an earlier parameter is not given). */
typedef struct page_edit {
    uint32_t on; /* the track's on/off state to store */
    const dk_generator_info *generator;
    uint32_t has_value; /* 1 when `param` is turned, 0 for a turn of ON or of the generator */
    uint32_t param;
    int32_t value;
    uint32_t
        freeze; /* 1 when the turn is a Freeze: `on` (0) is stored first, and the track's rested trigs are muted only if that was done */
} page_edit;

/* The cells there are: none without a track, ON and the generator for a generator this build lacks. */
uint32_t track_cells_count(const track_input *in);

/* Cell `index` (below the count) as the behaviour turns it. ON, the generator, a choice and a small number take the stock stepped feel, in plain integers; a number with a large range takes the stock
 * encoder role, in words of 256. A length parameter ends at the track's length, when that is known. */
void track_cells_fill(const track_input *in, uint32_t index, dk_cell *out);

/* What cell `index` (below the count) shows. */
void track_cells_face(const track_input *in, uint32_t index, track_cell_face *out);

/* The new value `value` of cell `index`, in the cell's own units. 1 and `out` set when something is to be stored; 0 when nothing changes. ON to 0 with `func` (FUNC is held) on a track that mantra drives (its
 * generator is known, no other module owns it) is a Freeze (`freeze` 1); FUNC changes no other cell. A generator keeps the values stored for each, so a new one gives no value. */
int track_cells_edit(page_edit *out, const track_input *in, uint32_t index, int32_t value,
                     uint32_t func);

#endif
