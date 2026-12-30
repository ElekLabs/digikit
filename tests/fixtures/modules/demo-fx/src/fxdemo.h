/* test/demo-fx: the one source of the demo effect's parameters and of its digikit FX page design. The parameter table below is plain data, read twice: by src/module.c (it registers the
   effect from it) and by src/page.c (it draws the design from it). The drawing is a pure function of a `fxdemo_view`.
   The design is a digikit FX page design: on the device the effect is on the stock FX page until fx step F6 adds an FX canvas hook, so only the host stories (sdk/stories/scenarios/demo_fx.c)
   draw it. Pages: the parameters, the stock 4 x 2 grid with parameter i in cell i (page 0), and the effect's routes (page 1). */
#ifndef FXDEMO_H
#define FXDEMO_H
#include <stdint.h>
#include <dk/design/glyph.h>
#include <dk/platform/canvas.h>
#include "../../../../../sdk/stories/param_table.h"

enum { FXDEMO_PAGES = 2, FXDEMO_PARAMS = 4, FXDEMO_OPTIONS = DK_TABLE_OPTIONS, FXDEMO_TEXT = 8 };

/** The kind of value a parameter shows: it picks the widget. */
typedef enum fxdemo_kind {
    FXDEMO_MIX, /**< the effect's MIX knob (the framework's: the effect's `mix_def`), a knob */
    FXDEMO_KNOB, /**< a continuous parameter of the effect's page, drawn with the glyph of its skin */
    FXDEMO_CHOICE /**< one of FXDEMO_OPTIONS, shown as the icon of the option */
} fxdemo_kind;

/* the rows of the table are the shared rows of sdk/stories/param_table.h; an effect's rows have DK_TABLE_NO_ROW */
typedef dk_table_option fxdemo_option;
typedef dk_table_param fxdemo_param;

extern const fxdemo_param fxdemo_params[FXDEMO_PARAMS];

/** The glyph of the set with this id, or NULL (`dk_table_glyph` traps on an id it does not know): the module links a table of the glyphs it spells, the host stories use the runner's set. */
const dk_glyph *fxdemo_glyph(const char *id);

/** What the pages show: the value of every parameter, the one selected (its value replaces its label; -1 for none), the routes the effect allows (DK_ROUTE_*) and the one in force. */
typedef struct fxdemo_view {
    int32_t value[FXDEMO_PARAMS];
    int32_t selected;
    uint32_t allowed;
    uint32_t active;
} fxdemo_view;

/** Every value at its default, nothing selected, both routes allowed, the master in force (the effect's registration). */
void fxdemo_view_defaults(fxdemo_view *view);

/** The text of a value of parameter `index`, as the selected cell shows it. */
void fxdemo_value_text(char out[FXDEMO_TEXT], uint32_t index, int32_t value);

/** Draws page `page` on `canvas`, the page canvas: the parameter page (page 0) or the route tags (page 1). */
void fxdemo_page_draw(const dk_canvas *canvas, uint32_t page, const fxdemo_view *view);

#endif
