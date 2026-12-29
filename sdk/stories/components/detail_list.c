/* Stories of the detail list component (<dk/ui/components/detail_list.h>). */
#include <dk/ui/components/detail_list.h>
#include <dk/ui/ui.h>
#include "../stories.h"

static const dk_detail_list_item items[] = {
    {.name = "CUTOFF", .value = "CC 74", .right = "CHAN 1"},
    {.name = "DECAY", .value = "CC 75", .right = "CHAN 1"},
    {.name = "RESONANCE", .value = "CC 76", .right = "CHAN 1"},
};

static dk_detail_list_view view_of(const dk_detail_list_item *rows, uint32_t count)
{
    dk_detail_list_view v = {0};
    v.items = rows;
    v.count = count;
    v.group = "TRACK 1";
    v.device = dk_story_device();
    return v;
}

/* a list that fits: no scroll bar */
static void detail_list_showcase(const dk_canvas *c)
{
    const dk_detail_list_view v = view_of(items, 3);
    dk_detail_list_draw(c, &v);
}
/* no rows: the heading only; a screen draws an empty page in this place */
static void detail_list_none(const dk_canvas *c)
{
    const dk_detail_list_view v = view_of(items, 0);
    dk_detail_list_draw(c, &v);
}
/* a value that does not fit beside its name shows in the opened row only */
static void detail_list_wide(const dk_canvas *c)
{
    static const dk_detail_list_item wide[] = {
        {.name = "CUTOFF", .value = "CC 74"},
        {.name = "A NAME AS WIDE AS THE ROW", .value = "NRPN 127:127"},
        {.name = "MARKED", .value = "CC 1", .alert = 1},
    };
    const dk_detail_list_view v = view_of(wide, 3);
    dk_detail_list_draw(c, &v);
}

/* a cursor past the end of a list that ends with a heading: the last item opens, not the heading */
static void detail_list_past_end(const dk_canvas *c)
{
    static const dk_detail_list_item ending[] = {
        {.name = "CUTOFF", .value = "CC 74"},
        {.name = "DECAY", .value = "CC 75"},
        {.name = "TRACK 2", .header = 1},
    };
    dk_detail_list_view v = view_of(ending, 3);
    v.cursor = 99;
    dk_detail_list_draw(c, &v);
}

static const dk_story detail_list_stories[] = {
    {"detail-list-past-end", detail_list_past_end, 0,
     "a cursor past a last heading opens the last item", DK_STORY_SCREEN},
    {"detail-list-showcase", detail_list_showcase, 0,
     "a heading, the opened row and the rows below it", DK_STORY_SCREEN},
    {"detail-list-none", detail_list_none, 0, "no rows: the heading only", DK_STORY_SCREEN},
    {"detail-list-wide", detail_list_wide, 0,
     "a value that does not fit beside its name is not in the row, and the alert mark",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_detail_list(unsigned *count)
{
    *count = (unsigned)(sizeof detail_list_stories / sizeof detail_list_stories[0]);
    return detail_list_stories;
}
