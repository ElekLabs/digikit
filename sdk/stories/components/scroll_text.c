/* Stories of the scrolling text component (<dk/ui/components/scroll_text.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { PHASES = 3, ROW_X = 1, ROW_TEXT_H = 6 };
static const char *const long_name = "KICK DRUM LONG SAMPLE NAME 01";

/* the room of a row's text: the row's box less the stock text origin on both sides */
static dk_sub_canvas row_room(const dk_canvas *row)
{
    return dk_canvas_sub(row, ROW_X, DK_LIST_COMPACT_TEXT_Y, (int32_t)row->width - 2 * ROW_X,
                         ROW_TEXT_H);
}

/* a selected compact row, which is its box: the text in its room after `steps` steps from a reset, the whole row inverted as the stock does */
static void scroll_row(const dk_canvas *row, const char *text, int32_t steps)
{
    dk_sub_canvas room = row_room(row);
    dk_scroll_text s = dk_scroll_text_make();
    dk_scroll_text_wind(&s, steps * DK_SCROLL_TEXT_STEP_MS);
    dk_scroll_text_advance(&room.canvas, text, &s, 0);
    row->fill_rect(row, 0, 0, (int32_t)row->width - 1, DK_LIST_COMPACT_BAR_H - 1, 0);
    dk_scroll_text_draw(&room.canvas, text, &s);
    row->invert_rect(row, 0, 0, (int32_t)row->width - 1, DK_LIST_COMPACT_BAR_H - 1);
}

/* the rows of a list of the width of a side panel, from the top of the canvas */
static dk_sub_canvas panel_area(const dk_canvas *c)
{
    return dk_layout_place(c, DK_PANEL_RIGHT_W, (int32_t)c->height, DK_ALIGN_CENTER, DK_ALIGN_TOP);
}

/* the same long name at three moments: at the start (the 0.9 s wait), mid-way and at the end of its bounce (finding 209) */
static void scroll_text_showcase(const dk_canvas *c)
{
    static const int32_t at[PHASES] = {0, 18, 30};
    dk_sub_canvas area = panel_area(c), row[PHASES];
    dk_layout_list_rows(&area.canvas, DK_LIST_COMPACT_PITCH, 3, row);
    for (int i = 0; i < PHASES; i++)
        scroll_row(&row[i].canvas, long_name, at[i]);
}
/* a text that fits its row never moves, however long it is waited for */
static void scroll_text_fits(const dk_canvas *c)
{
    dk_sub_canvas area = panel_area(c), row[1];
    dk_layout_list_rows(&area.canvas, DK_LIST_COMPACT_PITCH, 1, row);
    scroll_row(&row[0].canvas, "KICK 01", 200);
}
/* an empty text and no text draw an empty row */
static void scroll_text_empty(const dk_canvas *c)
{
    dk_sub_canvas area = panel_area(c), row[2];
    dk_layout_list_rows(&area.canvas, DK_LIST_COMPACT_PITCH, 2, row);
    scroll_row(&row[0].canvas, "", 50);
    scroll_row(&row[1].canvas, 0, 50);
}
/* a text one character too wide: at its start, and one character on after the wait */
static void scroll_text_one_over(const dk_canvas *c)
{
    static const char *alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ012345";
    dk_sub_canvas area = panel_area(c), row[2];
    dk_sub_canvas room;
    char text[33];
    dk_layout_list_rows(&area.canvas, DK_LIST_COMPACT_PITCH, 2, row);
    room = row_room(&row[0].canvas);
    dk_text_fit_append(text, 0, 32, alphabet,
                       dk_scroll_text_fit(&room.canvas, alphabet, (int32_t)room.canvas.width) + 1);
    scroll_row(&row[0].canvas, text, 0);
    scroll_row(&row[1].canvas, text, 12);
}

static const dk_story scroll_text_stories[] = {
    {"scroll-text-showcase", scroll_text_showcase, 0,
     "a long name in a selected compact row at three moments: the start, mid-way and the end of its bounce (finding 209)",
     DK_STORY_PAGE},
    {"scroll-text-fits", scroll_text_fits, 0, "a text that fits its row never moves",
     DK_STORY_PAGE},
    {"scroll-text-empty", scroll_text_empty, 0, "an empty text and no text draw an empty row",
     DK_STORY_PAGE},
    {"scroll-text-one-over", scroll_text_one_over, 0,
     "a text one character too wide: at its start, and one character on after the wait",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_scroll_text(unsigned *count)
{
    *count = (unsigned)(sizeof scroll_text_stories / sizeof scroll_text_stories[0]);
    return scroll_text_stories;
}
