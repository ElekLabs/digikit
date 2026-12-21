/* The contract story of the route component (<dk/ui/components/route.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

static void route_contract(const dk_canvas *c)
{
    dk_route_draw(c, DK_ROUTE_MASTER | DK_ROUTE_SEND, DK_ROUTE_SEND, 0);
}

static const dk_story route_contract_stories[] = {
    {"route-contract", route_contract, "route", "both routes allowed, the send in force",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_route_contract(unsigned *count)
{
    *count = (unsigned)(sizeof route_contract_stories / sizeof route_contract_stories[0]);
    return route_contract_stories;
}
