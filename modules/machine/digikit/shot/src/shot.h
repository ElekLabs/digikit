/* shot.h: the internal header of the SHOT module. */
#ifndef SHOT_H
#define SHOT_H
#include <dk/core/module.h>
#include <dk/machines/gen/machine.h>
#include <dk/page/page.h>
#include <dk/sample/pool.h>
#include <dk/sample/view.h>
#include <dk/ui/widgets/slot.h>
#include <dk/ui/widgets/tune.h>
#include <dk/ui/widgets/zoom.h>
#include <dk/platform/ui.h>
#include "shot_params.h"
#include "sample_view.h"

/* Both pages bind the sample knobs to these encoder positions, E to H, and the wave page the zoom to C (module.c); the wave page sets the turn scale of the markers (pages.c). */
enum {
    SHOT_WAVE_SLOT_ZOOM = 2,
    SHOT_WAVE_SLOT_START = 4,
    SHOT_WAVE_SLOT_LOOP = 5,
    SHOT_WAVE_SLOT_XFD = 6,
    SHOT_WAVE_SLOT_END = 7,
    SHOT_UNIT_RAW = 256
};
/* The fraction dot of the controls page's tune cell (pages.c), a lit pixel from the top left of the tune knob box (17 x 17, DK_KNOB_BOX_W/H): the one place the page draws it
   and the tests read it. */
enum { SHOT_TUNE_DOT_X = 1, SHOT_TUNE_DOT_Y = 15 };

extern sample_view shot_samples; /* the pool view of both pages (module.c) */

void shot_controls_draw(const dk_canvas *c, const dk_page_state *f);
/* Give every track's viewport its header; once, at module init. */
void shot_range_init(void);
void shot_range_draw(const dk_canvas *c, const dk_page_state *f);
void shot_range_input(const dk_input_event *event, const dk_page_state *state);

#endif
