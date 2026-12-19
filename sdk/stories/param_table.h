/* param_table.h: what the demo fixtures (tests/fixtures/modules/demo-machine and demo-fx) share. Each keeps a table of parameters as plain data, read twice (the module registers from it, the
   page draws from it); this header holds the parts of that which are the same for both: the row of the table, the clamp, the defaults, the text of a number or a choice, the glyph of an id
   (one owner: the table), the picture of a choice cell and the page that draws cells with pictures. Header only, no state, no firmware call, so the module, the host stories and a host test include the same code. */
#ifndef DK_STORY_PARAM_TABLE_H
#define DK_STORY_PARAM_TABLE_H
#include <stdint.h>
#include <dk/design/glyph.h>
#include <dk/platform/canvas.h>
#include <dk/ui/ui.h>

enum {
    DK_TABLE_OPTIONS = 4, /* the options of a choice parameter */
    DK_TABLE_NO_ROW = -1  /* the `row` of a parameter that is no word of a machine */
};

/** One option of a choice parameter. */
typedef struct dk_table_option {
    const char *glyph; /**< id of the option's icon in the glyph set */
    const char *text;  /**< the text of the value */
} dk_table_option;

/** One row of a parameter table. The fixture's own enum of kinds is the `kind`. */
typedef struct dk_table_param {
    const char *name;      /**< the parameter's name on its page */
    const char *label;     /**< the cell's label */
    int32_t kind;          /**< the fixture's kind of value: it picks the widget */
    int32_t min, max, def; /**< the range and the default, in the units shown */
    const char *
        skin; /**< id of the glyph of the cell (the value glyph, the slot or zoom icon); NULL for none */
    const dk_table_option *options; /**< DK_TABLE_OPTIONS entries of a choice, else NULL */
    int32_t
        row; /**< a machine word's stock row template (DK_ROW_*); DK_TABLE_NO_ROW for an effect's parameter */
} dk_table_param;

/** The glyph of the set with this id, or NULL: each build links its own (the module the glyphs it spells, the host the whole set). */
typedef const dk_glyph *dk_table_resolve(const char *id);

/** The value inside the range of its row. */
static inline int32_t dk_table_clamp(int32_t v, const dk_table_param *p)
{
    return v < p->min ? p->min : v > p->max ? p->max : v;
}

/** Every value at the default of its row. */
static inline void dk_table_defaults(int32_t *value, const dk_table_param *params, uint32_t count)
{
    for (uint32_t i = 0; i < count; i++)
        value[i] = params[i].def;
}

/** The glyph of a table id: NULL for no id; an id the resolver does not know is a table error and traps (the device module refuses to load first: `dk_table_glyphs_known`). */
static inline const dk_glyph *dk_table_glyph(dk_table_resolve *resolve, const char *id)
{
    const dk_glyph *g = id ? resolve(id) : 0;
    if (id && !g)
        __builtin_trap();
    return g;
}

/** 0 when the resolver knows every glyph id of the rows (skin and options), else -1: the check a module runs in init, so a table and its glyph list that part fail at load. */
static inline int32_t dk_table_glyphs_known(dk_table_resolve *resolve, const dk_table_param *params,
                                            uint32_t count)
{
    for (uint32_t i = 0; i < count; i++) {
        if (params[i].skin && !resolve(params[i].skin))
            return -1;
        for (uint32_t k = 0; params[i].options && k < DK_TABLE_OPTIONS; k++)
            if (!resolve(params[i].options[k].glyph))
                return -1;
    }
    return 0;
}

/** Writes `v` in decimal (with a minus sign) at `out`, cut to `size - 1` characters; returns the characters written (no terminator). */
static inline uint32_t dk_table_put_number(char *out, uint32_t size, int32_t v)
{
    char digits[11];
    uint32_t n = 0, at = 0;
    uint32_t mag = v < 0 ? (uint32_t)-v : (uint32_t)v;
    do {
        digits[n++] = (char)('0' + mag % 10);
        mag /= 10;
    } while (mag);
    if (v < 0 && at + 1 < size)
        out[at++] = '-';
    while (n && at + 1 < size)
        out[at++] = digits[--n];
    return at;
}

/** Writes `s` at `out`, cut to `size - 1` characters; returns the characters written (no terminator). */
static inline uint32_t dk_table_put_string(char *out, uint32_t size, const char *s)
{
    uint32_t at = 0;
    while (s[at] && at < size - 1) {
        out[at] = s[at];
        at++;
    }
    return at;
}

/** What the picture of a choice cell draws: the icons of the options and the one shown. */
typedef struct dk_table_choice {
    const dk_glyph *icons[DK_TABLE_OPTIONS];
    uint32_t shown;
} dk_table_choice;

/** Fills `choice` for choice row `p` showing option `value`. */
static inline void dk_table_choice_set(dk_table_choice *choice, dk_table_resolve *resolve,
                                       const dk_table_param *p, int32_t value)
{
    for (uint32_t k = 0; k < DK_TABLE_OPTIONS; k++)
        choice->icons[k] = dk_table_glyph(resolve, p->options[k].glyph);
    choice->shown = (uint32_t)value;
}

/** The `picture` of a choice cell: `arg` is a `dk_table_choice`. */
static inline void dk_table_choice_picture(const dk_canvas *box, const void *arg)
{
    const dk_table_choice *choice = arg;
    dk_choice_icon_draw(box, DK_PLACE_CENTER, choice->icons, DK_TABLE_OPTIONS, choice->shown);
}
/** A cell of a table page: the cell and, for a kind that is no value glyph, the picture function and its data. */
typedef struct dk_table_cell {
    dk_param_cell cell;
    dk_param_picture_fn *picture; /**< NULL: the cell's glyph or the default knob */
    const void *picture_arg;
} dk_table_cell;

/** The stock parameter page (`dk_param_page_draw`) with a picture of the cell's own where it has one: `n` cells, the rest of the grid the empty placeholder. */
static inline void dk_table_page_draw(const dk_canvas *c, const dk_table_cell *cells, uint32_t n)
{
    static const dk_param_cell empty = {.state = DK_CELL_EMPTY};
    const dk_param_page_style page = dk_param_page_style_stock();
    const dk_grid grid = dk_knob_grid(page.cols);
    dk_sub_canvas area =
        dk_canvas_sub(c, page.x, page.y, (int32_t)c->width - page.x, (int32_t)c->height - page.y);
    for (uint32_t k = 0; k < page.cols * page.rows; k++) {
        dk_sub_canvas cell = dk_layout_grid_cell(&area.canvas, &grid, k);
        if (k < n)
            dk_param_cell_draw_picture(&cell.canvas, &cells[k].cell, cells[k].picture,
                                       cells[k].picture_arg, 0, 0);
        else
            dk_param_cell_draw(&cell.canvas, &empty, 0, 0);
    }
}
#endif
