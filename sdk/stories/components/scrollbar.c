/* Stories of the scrollbar component (<dk/ui/components/scrollbar.h>). */
#include <dk/ui.h>
#include "../stories.h"

/* a list screen: the title strip, the list beside its scrollbar in the body, the hint strip; the bar shows the second page of ten rows */
static void scrollbar_showcase(const dk_canvas *c)
{
    static const char *names[] = {"KICK", "SNARE", "HAT", "CLAP"};
    dk_sub_canvas title, body, hint, list, bar;
    dk_sub_canvas row[3];
    uint32_t visible;
    dk_layout_strips(c, &title, &body, &hint);
    dk_layout_list_area(&body.canvas, &list, &bar);
    visible = dk_layout_list_visible(&list.canvas, dk_selection_row_style_stock().pitch);
    dk_layout_list_rows(&list.canvas, dk_selection_row_style_stock().pitch, visible, row);
    dk_title_bar_draw(&title.canvas, "DRUMS", 0);
    for (uint32_t i = 0; i < visible; i++)
        dk_selection_row_draw(&row[i].canvas, 0, names[i], i == 1, 0);
    dk_scrollbar_draw(&bar.canvas, 1, visible, 10, 0);
    dk_hint_strip_draw(&hint.canvas, "NO: BACK", 0);
}
/* a bar of its own: a box of a bar's width over the whole height, the thumb at three offsets */
static void bar_at(const dk_canvas *c, uint32_t offset, uint32_t visible, uint32_t count, unsigned slot)
{
    dk_sub_canvas col[4], bar;
    dk_layout_cols(c, 4, 0, col);
    bar = dk_layout_place(&col[slot].canvas, DK_LIST_SCROLL_W, (int32_t)c->height, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_scrollbar_draw(&bar.canvas, offset, visible, count, 0);
}
static void scrollbar_positions(const dk_canvas *c)
{
    bar_at(c, 0, 4, 12, 0);
    bar_at(c, 4, 4, 12, 1);
    bar_at(c, 8, 4, 12, 2);
    bar_at(c, 99, 4, 12, 3);
}
/* all rows visible: nothing to scroll */
static void scrollbar_nothing(const dk_canvas *c)
{
    bar_at(c, 0, 4, 4, 1);
}
/* a box lower than the minimum draws nothing; one of exactly the minimum is the smallest bar */
static void scrollbar_short(const dk_canvas *c)
{
    dk_sub_canvas col[2], low, small;
    dk_layout_cols(c, 2, 0, col);
    low = dk_layout_place(&col[0].canvas, DK_LIST_SCROLL_W, DK_LIST_SCROLL_MIN_H - 1, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    small = dk_layout_place(&col[1].canvas, DK_LIST_SCROLL_W, DK_LIST_SCROLL_MIN_H, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_scrollbar_draw(&low.canvas, 0, 4, 12, 0);
    dk_scrollbar_draw(&small.canvas, 1, 4, 12, 0);
}
/* visible 0: the thumb rounds to no rows and draws 2, at the offset */
static void scrollbar_no_visible(const dk_canvas *c)
{
    bar_at(c, 6, 0, 12, 1);
}
/* a thousand rows: the thumb rounds to no rows and draws 2 (no minimum size) */
static void scrollbar_tiny_thumb(const dk_canvas *c)
{
    bar_at(c, 300, 1, 1000, 1);
}
/* the 4 pixel strip of the sample, machine and mod destination lists: two columns of track */
static void scrollbar_narrow(const dk_canvas *c)
{
    const dk_scrollbar_style narrow = dk_scrollbar_style_stock_narrow();
    dk_sub_canvas col[2], bar;
    dk_layout_cols(c, 2, 0, col);
    bar = dk_layout_place(&col[0].canvas, DK_LIST_SCROLL_W, (int32_t)c->height, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_scrollbar_draw(&bar.canvas, 2, 4, 12, 0);
    bar = dk_layout_place(&col[1].canvas, DK_LIST_SCROLL_W_NARROW, (int32_t)c->height, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_scrollbar_draw(&bar.canvas, 2, 4, 12, &narrow);
}
/* a list: four rows of a selection row with the bar beside them */
static void scrollbar_contract(const dk_canvas *c)
{
    static const char *names[] = {"KICK", "SNARE", "HAT", "CLAP"};
    dk_sub_canvas list, bar, row[4];
    dk_layout_list_area(c, &list, &bar);
    dk_layout_list_rows(&list.canvas, dk_selection_row_style_stock().pitch, 4, row);
    for (int i = 0; i < 4; i++)
        dk_selection_row_draw(&row[i].canvas, 0, names[i], i == 1, 0);
    dk_scrollbar_draw(&bar.canvas, 2, 4, 10, 0);
}

static const dk_story scrollbar_stories[] = {
    {"scrollbar-showcase", scrollbar_showcase, 0, "a list screen: title, the list beside its scrollbar, hint strip; the bar at the second page of ten rows"},
    {"scrollbar-positions", scrollbar_positions, 0, "the thumb at the top, the middle, the end, and past the end (it clamps to the end)"},
    {"scrollbar-nothing", scrollbar_nothing, 0, "all rows visible: nothing to scroll, nothing drawn"},
    {"scrollbar-short", scrollbar_short, 0, "a box of 2 rows draws nothing; a box of 3 rows is the smallest bar"},
    {"scrollbar-no-visible", scrollbar_no_visible, 0, "visible 0: the thumb rounds to no rows and draws 2, at the offset"},
    {"scrollbar-tiny-thumb", scrollbar_tiny_thumb, 0, "a thousand rows: the thumb rounds to no rows and draws 2 (no minimum size)"},
    {"scrollbar-narrow", scrollbar_narrow, 0, "the menu strip of 5 columns (left) and the 4 column strip of the sample, machine and mod destination lists (right)"},
    {"scrollbar-contract", scrollbar_contract, "scrollbar", "four rows of a list with the bar beside them, over the whole screen"},
};

const dk_story *dk_stories_components_scrollbar(unsigned *count)
{
    *count = (unsigned)(sizeof scrollbar_stories / sizeof scrollbar_stories[0]);
    return scrollbar_stories;
}
