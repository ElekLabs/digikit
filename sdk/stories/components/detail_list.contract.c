/* The contract story of the detail list (<dk/ui/components/detail_list.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/components/detail_list.h>
#include <dk/ui/ui.h>
#include "../stories.h"

/* the heading with step squares, the opened row with keys, a group heading, a row with keys and the scroll bar */
static void detail_list_contract(const dk_canvas *c)
{
    static const dk_detail_list_item items[] = {
        {.name = "NEXT TRACK", .keys = {DK_KEY_FUNC, DK_KEY_UP, 1}},
        {.name = "OTHER", .header = 1},
        {.name = "MUTE", .keys = {DK_KEY_TRK, DK_KEY_NO, 1}},
        {.name = "SOLO"},
        {.name = "COPY"},
        {.name = "PASTE"},
        {.name = "CLEAR"},
    };
    dk_detail_list_view v = {0};
    v.items = items;
    v.count = sizeof items / sizeof items[0];
    v.item_count = v.count - 1; /* one row is a heading */
    v.group = "TRACK";
    v.steps = (dk_paging){1, 3};
    dk_detail_list_draw(c, &v);
}

static const dk_story detail_list_contract_stories[] = {
    {"detail-list-contract", detail_list_contract, "detail_list",
     "the heading, the opened row, a group heading and the scroll bar", DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_detail_list_contract(unsigned *count)
{
    *count =
        (unsigned)(sizeof detail_list_contract_stories / sizeof detail_list_contract_stories[0]);
    return detail_list_contract_stories;
}
