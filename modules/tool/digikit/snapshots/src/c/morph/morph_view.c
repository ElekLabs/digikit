/* morph_view: see morph_view.h. */
#include "morph_view.h"

#include <dk/ui/gen/imports.h>

#include "../edit/edit_view.h"
#include "morph_knob.h"

/* every pass of the UI */
#define TICK_MS 1

static struct {
    dk_ui *ui;
    const snapshots_calls *calls;
} g;

static void tick(void *arg)
{
    (void)arg;
    morph_pass(&morph_knob, g.calls, edit_session_on(edit_view_session()));
}

void morph_view_init(dk_ui *ui, const snapshots_calls *calls)
{
    g.ui = ui;
    g.calls = calls;
    dk_ui_tick(ui, tick, 0, TICK_MS);
}

void morph_view_fini(void)
{
    if (g.ui)
        dk_ui_tick(g.ui, tick, 0, 0);
}
