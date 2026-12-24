/* The contract story of the range markers (<dk/ui/widgets/range_markers.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* START at a tenth of the sample (active), END at nine tenths */
static void range_markers_contract(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_range_markers_view v = dk_range_markers_view_make();
    v.window.span = 48000;
    v.window.columns = 95;
    v.start_frame = 4800;
    v.end_frame = 43200;
    v.active = DK_RANGE_START;
    dk_range_markers_draw(&box.canvas, &v, 0);
}

static const dk_story range_markers_contract_stories[] = {
    {"range-markers-contract", range_markers_contract, "range_markers",
     "START (active, solid line, flag on top) and END (dotted line, flag below) and the rail between them",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_range_markers_contract(unsigned *count)
{
    *count = (unsigned)(sizeof range_markers_contract_stories /
                        sizeof range_markers_contract_stories[0]);
    return range_markers_contract_stories;
}
