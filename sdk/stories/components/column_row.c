/* Stories of the column row component (<dk/ui/components/column_row.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { COLUMN_GAP = 6, COLUMN_ROWS = 4 };

/* the rows of a list 90 pixels wide, from the top of the canvas */
static dk_sub_canvas column_area(const dk_canvas *c)
{
    return dk_layout_place(c, 90, (int32_t)c->height, DK_ALIGN_CENTER, DK_ALIGN_TOP);
}

/* one row of three columns, `steps` steps into the scroll of its name when it is selected: the name takes the room, the size and the kind keep the widths measured over the list */
static void column_draw(const dk_canvas *row, const char *name, const char *size, const char *kind,
                        int32_t size_w, int32_t kind_w, int selected, int32_t steps)
{
    const dk_column_spec spec[3] = {{DK_COLUMN_FLEX, 0, COLUMN_GAP},
                                    {DK_COLUMN_FIXED, size_w, COLUMN_GAP},
                                    {DK_COLUMN_FIXED, kind_w, 0}};
    const dk_column_cell cell[3] = {
        {name, DK_ALIGN_LEFT}, {size, DK_ALIGN_RIGHT}, {kind, DK_ALIGN_RIGHT}};
    const dk_column_row_view view = {0, 3, spec, cell};
    dk_scroll_text s = dk_scroll_text_make();
    dk_scroll_text_wind(&s, steps * DK_SCROLL_TEXT_STEP_MS);
    dk_column_row_advance(row, &view, &s, 0);
    dk_column_row_draw(row, &view, selected ? &s : 0, selected, 0);
}

static const char *const column_sizes[COLUMN_ROWS] = {"9K", "212K", "48K", "1.2M"};
static const char *const column_kinds[COLUMN_ROWS] = {"SYN", "FX", "TOOL", "LFO"};

/* four rows of three columns, one selected: the size and the kind columns line up whatever their texts, the name takes the rest */
static void column_row_showcase(const dk_canvas *c)
{
    static const char *const names[COLUMN_ROWS] = {"FM 4OP", "REVERB", "SEQ LOG", "LFO SHAPES"};
    const int32_t size_w = dk_layout_widest_text(c, column_sizes, COLUMN_ROWS);
    const int32_t kind_w = dk_layout_widest_text(c, column_kinds, COLUMN_ROWS);
    dk_sub_canvas area = column_area(c), row[COLUMN_ROWS];
    dk_layout_list_rows(&area.canvas, DK_LIST_COMPACT_PITCH, COLUMN_ROWS, row);
    for (int i = 0; i < COLUMN_ROWS; i++)
        column_draw(&row[i].canvas, names[i], column_sizes[i], column_kinds[i], size_w, kind_w,
                    i == 1, 0);
}
/* a name wider than its room: cut where the fixed columns begin when unselected, and scrolled when selected (at its start, part-way and at its end) */
static void column_row_long_name(const dk_canvas *c)
{
    static const char *const name = "THE LONG WAVETABLE SYNTH MACHINE";
    static const int32_t steps[4] = {0, 0, 13, 20};
    const int32_t size_w = dk_layout_widest_text(c, column_sizes, COLUMN_ROWS);
    const int32_t kind_w = dk_layout_widest_text(c, column_kinds, COLUMN_ROWS);
    dk_sub_canvas area = column_area(c), row[4];
    dk_layout_list_rows(&area.canvas, DK_LIST_COMPACT_PITCH, 4, row);
    for (int i = 0; i < 4; i++)
        column_draw(&row[i].canvas, name, "212K", "SYN", size_w, kind_w, i > 0, steps[i]);
}
/* a row narrower than its fixed columns: the name gives way to nothing and the fixed columns stay whole; a row with no texts in a column leaves it empty */
static void column_row_edge(const dk_canvas *c)
{
    const int32_t size_w = dk_layout_widest_text(c, column_sizes, COLUMN_ROWS);
    const int32_t kind_w = dk_layout_widest_text(c, column_kinds, COLUMN_ROWS);
    dk_sub_canvas area = column_area(c), row[3], narrow;
    dk_layout_list_rows(&area.canvas, DK_LIST_COMPACT_PITCH, 3, row);
    narrow = dk_canvas_sub(&row[0].canvas, 0, 0,
                           size_w + kind_w + 2 * COLUMN_GAP + 2 * DK_LIST_COMPACT_TEXT_X,
                           DK_LIST_COMPACT_BAR_H);
    column_draw(&narrow.canvas, "NARROW", "212K", "SYN", size_w, kind_w, 0, 0);
    column_draw(&row[1].canvas, "NO SIZE HERE", 0, "FX", size_w, kind_w, 0, 0);
    column_draw(&row[2].canvas, "", "9K", "FX", size_w, kind_w, 0, 0);
}

/* a wide right column: the right-aligned value keeps its width and the label is cut to the room left (unselected), or scrolls (selected: at its start, part-way and at its end) */
static void column_row_wide_right(const dk_canvas *c)
{
    static const char *const name = "NEXT TRACK WITH A LONG LABEL";
    static const char *const values[1] = {"TAKEN BY MANTRA"};
    static const int32_t steps[4] = {0, 0, 16, 40};
    const int32_t value_w = dk_layout_widest_text(c, values, 1);
    dk_sub_canvas area = column_area(c), row[4];
    dk_layout_list_rows(&area.canvas, DK_LIST_COMPACT_PITCH, 4, row);
    for (int i = 0; i < 4; i++) {
        const dk_column_spec spec[2] = {{DK_COLUMN_FLEX, 0, COLUMN_GAP},
                                        {DK_COLUMN_FIXED, value_w, 0}};
        const dk_column_cell cell[2] = {{name, DK_ALIGN_LEFT}, {values[0], DK_ALIGN_RIGHT}};
        const dk_column_row_view view = {0, 2, spec, cell};
        dk_scroll_text s = dk_scroll_text_make();
        dk_scroll_text_wind(&s, steps[i] * DK_SCROLL_TEXT_STEP_MS);
        dk_column_row_advance(&row[i].canvas, &view, &s, 0);
        dk_column_row_draw(&row[i].canvas, &view, i > 0 ? &s : 0, i > 0, 0);
    }
}
/* a fixed column's text wider than the whole row: cut by whole characters at its box, right-aligned text included */
static void column_row_fixed_cut(const dk_canvas *c)
{
    dk_sub_canvas area = column_area(c), row[2];
    dk_layout_list_rows(&area.canvas, DK_LIST_COMPACT_PITCH, 2, row);
    for (int i = 0; i < 2; i++) {
        const dk_column_spec spec[2] = {{DK_COLUMN_FLEX, 0, COLUMN_GAP}, {DK_COLUMN_FIXED, 40, 0}};
        const dk_column_cell cell[2] = {
            {"LABEL", DK_ALIGN_LEFT},
            {"A VALUE WIDER THAN ITS COLUMN", i ? DK_ALIGN_RIGHT : DK_ALIGN_LEFT}};
        const dk_column_row_view view = {0, 2, spec, cell};
        dk_column_row_draw(&row[i].canvas, &view, 0, 0, 0);
    }
}

/* the shortcuts list: action, mark and keys; the mark column is as wide as the widest mark, so the keys line up whatever the marks, and a row with no mark leaves its box empty */
static void column_row_marks(const dk_canvas *c)
{
    static const char *const names[COLUMN_ROWS] = {"NEXT TRACK", "RANDOM MANTRA", "PAGE JUMP",
                                                   "RECORD"};
    static const char *const keys[COLUMN_ROWS] = {"FUNC+UP", "FLTR", "TRIG+3", "YES"};
    static const dk_column_mark marks[COLUMN_ROWS] = {DK_COLUMN_MARK_CLASH, DK_COLUMN_MARK_STOCK,
                                                      DK_COLUMN_MARK_PAGE, DK_COLUMN_MARK_NONE};
    /* the list box and the column gaps of the SHORTCUTS page (shortcuts_draw.c) */
    const dk_column_spec spec[3] = {
        {DK_COLUMN_FLEX, 0, 2},
        dk_column_mark_spec(c, 4),
        {DK_COLUMN_FIXED, dk_layout_widest_text(c, keys, COLUMN_ROWS), 0}};
    dk_sub_canvas area, bar, row[COLUMN_ROWS];
    dk_layout_list_area(c, &area, &bar);
    dk_layout_list_rows(&area.canvas, DK_LIST_COMPACT_PITCH, COLUMN_ROWS, row);
    for (int i = 0; i < COLUMN_ROWS; i++) {
        const dk_column_cell cell[3] = {{names[i], DK_ALIGN_LEFT},
                                        {dk_column_mark_text(marks[i]), DK_ALIGN_LEFT},
                                        {keys[i], DK_ALIGN_RIGHT}};
        const dk_column_row_view view = {0, 3, spec, cell};
        dk_column_row_draw(&row[i].canvas, &view, 0, i == 1, 0);
    }
}

static const dk_story column_row_stories[] = {
    {"column-row-marks", column_row_marks, 0,
     "a list of shortcuts: label, a one character mark (clash, stock, page-only, changed) and the keys; the mark column has one width for every row, the row with no mark leaves it empty",
     DK_STORY_SCREEN},
    {"column-row-wide-right", column_row_wide_right, 0,
     "a wide right column keeps its width: the first row's label is cut to the room left and the selected rows scroll it (at its start, part-way and at its end), the value never moving",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"column-row-fixed-cut", column_row_fixed_cut, 0,
     "a fixed column's text wider than its box is cut by whole characters, left- or right-aligned, not drawn into the next column",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"column-row-showcase", column_row_showcase, 0,
     "four rows of name, size and kind columns: size and kind aligned over the rows, the name takes the rest, one row selected",
     DK_STORY_PAGE},
    {"column-row-long-name", column_row_long_name, 0,
     "a name wider than its room: cut where the fixed columns begin, and the selected row scrolled at the start, part-way and at the end",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"column-row-edge", column_row_edge, 0,
     "a row narrower than its fixed columns, a row with an empty column and a row with an empty name",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
};

const dk_story *dk_stories_components_column_row(unsigned *count)
{
    *count = (unsigned)(sizeof column_row_stories / sizeof column_row_stories[0]);
    return column_row_stories;
}
