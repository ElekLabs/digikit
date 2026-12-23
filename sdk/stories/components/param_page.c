/* Stories of the parameter page component (<dk/ui/components/param_page.h>): the stock 4 x 2 grid of knob cells, placeholders for the cells with no parameter, other grids through the style. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the eight cells of a full page: knob, bipolar knob, fader and switch glyphs over two rows */
static void full_page(dk_param_cell cells[8])
{
    static const char *const glyph[8] = {"widget/knob",   "widget/knob-bipolar", "widget/fader",
                                         "widget/switch", "widget/knob",         "widget/knob",
                                         "widget/knob",   "widget/knob"};
    static const char *const label[8] = {"CUT", "PAN", "LEV", "ACT", "DEC", "ATK", "REL", "AMT"};
    for (unsigned k = 0; k < 8; k++) {
        dk_param_cell cell = {.label = label[k],
                              .glyph = dk_story_glyph(glyph[k]),
                              .value = (int32_t)(16 * k),
                              .max = 127};
        cells[k] = cell;
    }
    cells[2].selected = 1;
    cells[2].value_text = "-6.0DB";
}

/* the stock page: 4 columns by 2 rows, eight parameters */
static void param_page_showcase(const dk_canvas *c)
{
    dk_param_cell cells[8];
    full_page(cells);
    dk_param_page_draw(c, cells, 8, dk_story_glyph("widget/knob"), 0, 0);
}
/* a page of three parameters: the other five cells of the grid draw the empty placeholder */
static void param_page_partial(const dk_canvas *c)
{
    dk_param_cell cells[8];
    full_page(cells);
    dk_param_page_draw(c, cells, 3, dk_story_glyph("widget/knob"), 0, 0);
}
/* an unavailable cell shows the padlock in place of its knob and keeps its label; an empty cell between two parameters keeps its place */
static void param_page_unavailable(const dk_canvas *c)
{
    dk_param_cell cells[8];
    full_page(cells);
    cells[1].state = DK_CELL_UNAVAILABLE;
    cells[2].state = DK_CELL_EMPTY;
    dk_param_page_draw(c, cells, 4, dk_story_glyph("widget/knob"), 0, 0);
}
/* another grid through the style: one row of four cells at the top-left pixel of the box */
static void param_page_one_row(const dk_canvas *c)
{
    dk_param_cell cells[8];
    dk_param_page_style one_row = dk_param_page_style_stock();
    full_page(cells);
    one_row.cols = 4;
    one_row.rows = 1;
    one_row.x = 0;
    one_row.y = 0;
    dk_param_page_draw(c, cells, 3, dk_story_glyph("widget/knob"), &one_row, 0);
}
/* more cells than the grid holds: the cells past the grid are not drawn */
static void param_page_overfull(const dk_canvas *c)
{
    dk_param_cell cells[8];
    dk_param_page_style small = dk_param_page_style_stock();
    full_page(cells);
    small.cols = 3;
    small.rows = 1;
    small.x = 0;
    small.y = 0;
    dk_param_page_draw(c, cells, 8, dk_story_glyph("widget/knob"), &small, 0);
}

static const dk_story param_page_stories[] = {
    {"param-page-showcase", param_page_showcase, 0,
     "the stock parameter page: 4 columns by 2 rows of eight parameters, one selected",
     DK_STORY_PAGE},
    {"param-page-partial", param_page_partial, 0,
     "three parameters: the five cells with none draw the empty placeholder", DK_STORY_PAGE},
    {"param-page-unavailable", param_page_unavailable, 0,
     "an unavailable cell (the padlock in place of the knob) and an empty cell among parameters",
     DK_STORY_PAGE},
    {"param-page-one-row", param_page_one_row, 0,
     "another grid through the style: one row of four cells, the fourth a placeholder",
     DK_STORY_PAGE},
    {"param-page-overfull", param_page_overfull, 0,
     "eight cells given to a grid of three: the cells past the grid are not drawn", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_param_page(unsigned *count)
{
    *count = (unsigned)(sizeof param_page_stories / sizeof param_page_stories[0]);
    return param_page_stories;
}
