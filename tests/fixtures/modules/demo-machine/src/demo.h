/* test/demo-machine: the one source of the demo machine's look. The parameter table below is plain data, read twice: by src/module.c (it registers the
   pages and parameters from it) and by src/page.c (it draws the pages from it). The drawing is a pure function of a `demo_view`, so the host stories
   (sdk/stories/scenarios/demo_machine.c), the module on the emulator and its device test draw the same pages from the same code.
   Pages: DEMO_PAGES canvas pages (the replacement pair of the machines service) of up to DEMO_CELLS parameters in the stock 4 x 2 grid (the other cells draw the empty placeholder);
   parameter i is on page i / DEMO_CELLS in cell i % DEMO_CELLS, bound to the encoder of its cell.
   The first DEMO_WORDS parameters are words of the machine, in declaration order; the zoom is a local control (a UI-only value, no word). */
#ifndef DEMO_H
#define DEMO_H
#include <stdint.h>
#include <dk/page/page.h>
#include <dk/design/glyph.h>
#include <dk/platform/canvas.h>
#include "../../../../../sdk/stories/param_table.h"

enum {
    DEMO_PAGES = 2,
    DEMO_CELLS = 6,
    DEMO_PARAMS = 9,
    DEMO_WORDS = 8,
    DEMO_OPTIONS = DK_TABLE_OPTIONS,
    DEMO_TEXT = 8
};

/** The kind of value a parameter shows: it picks the widget. */
typedef enum demo_kind {
    DEMO_KNOB, /**< continuous, drawn with the glyph of its skin (a knob, a filter cutoff, an envelope decay) */
    DEMO_BIPOLAR, /**< continuous around the centre (pan) */
    DEMO_FADER,
    DEMO_SWITCH,
    DEMO_TUNE,   /**< the tune ring, in semitones around the centre */
    DEMO_SLOT,   /**< a sample slot */
    DEMO_CHOICE, /**< one of DEMO_OPTIONS, shown as the icon of the option */
    DEMO_ZOOM    /**< a local control: the ratio of a zoom, no word */
} demo_kind;

/* the rows of the table are the shared rows of sdk/stories/param_table.h; `row` is the stock row template of the word (DK_ROW_*), `skin` the glyph of the cell */
typedef dk_table_option demo_option;
typedef dk_table_param demo_param;

extern const demo_param demo_params[DEMO_PARAMS];
extern const char *const demo_titles[DEMO_PAGES];

/** The number of parameters on page `page` (DEMO_CELLS, fewer on the last page; 0 past the pages). */
uint32_t demo_page_cells(uint32_t page);

/** The glyph of the set with this id, or NULL (`dk_table_glyph` traps on an id it does not know): the module links a table of the glyphs it spells, the host stories use the runner's set. */
const dk_glyph *demo_glyph(const char *id);

/** What the pages show: the value of every parameter and the one selected (the last that changed; its value replaces its label), -1 for none. */
typedef struct demo_view {
    int32_t value[DEMO_PARAMS];
    int32_t selected;
} demo_view;

/** Every value at its default, nothing selected. */
void demo_view_defaults(demo_view *view);

/**
 * Takes the words of a page state (raw words: units * 256) into `view`; the parameter whose word differs from the view's is the selected one.
 * @return 1 when a word changed
 */
int32_t demo_view_observe(demo_view *view, const dk_page_state *state);

/** The text of a value of parameter `index`, as the selected cell shows it. */
void demo_value_text(char out[DEMO_TEXT], uint32_t index, int32_t value);

/** Draws page `page` of the machine on `canvas`, the page canvas: the stock parameter page grid (4 x 2) with the page's parameters first and placeholders after. */
void demo_page_draw(const dk_canvas *canvas, uint32_t page, const demo_view *view);

#endif
