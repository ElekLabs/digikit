/* page_model: what the device page of digikit/mantra shows and how a turn changes it. Pure: the caller passes the track's setting, the generator table, the track's length and the page, and gets the four knob
 * cells; a turn gives the generator and values to store. It calls no SDK function and draws nothing, so the host tests run it over any table. */
#ifndef PAGE_MODEL_H
#define PAGE_MODEL_H
#include <stdint.h>

#include "generator.h"
#include "track_settings.h"

/* The knob cells of a page. The first page is A: ON, B: the generator, C and D: the generator's first two parameters; the second page is A and B: its third and fourth parameters (nothing is repeated), C and D empty. */
#define PAGE_CELLS 4u
/* The parameters of a page: the first page has two (cells C and D), the second page two more (cells A and B). */
#define PAGE_PARAMS 2u
#define PAGE_TEXT_MAX (GENERATOR_MAX_LABEL + 1u)
#define PAGE_TITLE_MAX 40u

typedef enum page_state {
    PAGE_NO_TRACK, /* no project, or the selected track is not a voice track */
    PAGE_EDIT,     /* the track's generator is known: on or off, the cells can be turned */
    PAGE_TAKEN,    /* on, but another module owns the track: the cells can be turned */
    PAGE_GONE      /* the stored generator is not in this build */
} page_state;

/* The steps of the row: one page of the pattern, the steps the firmware's trig keys show. */
#define PAGE_STEPS 16u
/* No playhead on the page. */
#define PAGE_NO_PLAYHEAD (-1)

/* What the model is made from. */
typedef struct page_input {
    const dk_generator_info *generators; /* the table, `generator_count` entries */
    uint32_t generator_count;
    int32_t track;                /* the selected track, below 0 for none */
    const track_setting *setting; /* the track's setting; 0 when `track` is below 0 */
    uint32_t taken;               /* 1 when another module owns the track */
    uint32_t length;              /* the track's length in steps, 0 when unknown */
    uint32_t page; /* the page of parameters asked for; the last one when it is past the end */
    int32_t
        steps_page; /* the page of 16 steps the trig keys show, from 0; below 0 when the sequencer has none (no row) */
    int32_t
        position; /* the step playing now (0 to length - 1), below 0 when the transport is stopped */
} page_input;

/* One knob cell. An unused cell is the placeholder. */
typedef struct page_cell {
    uint32_t used;
    uint32_t toggle; /* an on/off cell: the view draws a switch, the value is 0 or 1 */
    char label[PAGE_TEXT_MAX];
    char text[PAGE_TEXT_MAX]; /* the value: a number, or the choice's label */
    int32_t value, min, max;  /* what the knob shows; a choice counts from 0 */
} page_cell;

typedef struct page_model {
    page_state state;
    char title[PAGE_TITLE_MAX];
    page_cell cells[PAGE_CELLS];
    uint32_t page, pages; /* the page of parameters, and how many there are */
    uint32_t first_step;  /* the first step of the row: 16 * the trig keys' page */
    uint32_t
        step_count; /* the steps of the row that the track has: 0 to 16, none past its length */
    int32_t
        playhead; /* the box of the row (0 to 15) of the step playing now, PAGE_NO_PLAYHEAD when it is not on the page or the transport is stopped */
} page_model;

void page_model_make(page_model *out, const page_input *in);

/* What a turn stores: on or off, the generator and, for a turn of a parameter, that one value (as `track_settings_set_param` takes it; an earlier parameter is not given). */
typedef struct page_edit {
    uint32_t on; /* the track's on/off state to store */
    const dk_generator_info *generator;
    uint32_t has_value; /* 1 when `param` is turned, 0 for a turn of ON or of the generator */
    uint32_t param;
    int32_t value;
    uint32_t
        freeze; /* 1 when the turn is a Freeze: `on` (0) is stored first, and the track's rested trigs are muted only if that was done */
} page_edit;

/* The turn of encoder `encoder` (0 is A) by `delta` detents, a larger step when `coarse`. 1 and `out` set when something changes; 0 when nothing does (an encoder with no cell, the end of the range, no track).
 * Turning B (the generator) keeps the values stored for each generator: it gives no value. Turning A right switches on and left switches off; more turning of the same direction changes nothing. Turning A left while `func` (FUNC is held) on a track that is on and that mantra drives is a Freeze (`freeze` 1, `on` 0); FUNC changes no other turn. Values are held to their range, a length parameter to the track's length; nothing wraps. */
int page_model_turn(page_edit *out, const page_input *in, uint32_t encoder, int32_t delta,
                    uint32_t coarse, uint32_t func);

/* The page of parameters LEFT and RIGHT move to: `direction` -1 or 1 from the page now, held to the first and last page (nothing wraps). The same page when there is one. */
uint32_t page_model_step(const page_model *m, int32_t direction);

#endif
