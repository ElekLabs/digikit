/* slot_key_view: see slot_key_view.h. */
#include "slot_key_view.h"

#include <dk/ui/gen/imports.h>

#include "../edit/edit_view.h"
#include "../line/header_view.h"
#include "../page/page_view.h"
#include "slot_key.h"

#define WATCH_MS 100

static struct {
    dk_ui *ui;
    const snapshots_calls *calls;
    watch seen;
} g;

static const slot_key_ports ports = {page_view_show, header_view_note};

static void tick(void *arg)
{
    (void)arg;
    if (edit_session_holds(edit_view_session(), g.calls->kit()))
        watch_drop(&g.seen, g.calls);
    else
        watch_pass(&g.seen, g.calls);
}

void slot_key_view_init(dk_ui *ui, const snapshots_calls *calls)
{
    g.ui = ui;
    g.calls = calls;
    dk_ui_tick(ui, tick, 0, WATCH_MS);
}

void slot_key_view(uint8_t slot)
{
    snapshots_answer answer;
    slot_key(edit_view_session(), &g.seen, &ports, slot, &answer);
}

void slot_key_view_catch_up(void)
{
    watch_catch_up(&g.seen, g.calls);
}

void slot_key_view_fini(void)
{
    if (!g.ui)
        return;
    dk_ui_tick(g.ui, tick, 0, 0);
    watch_drop(&g.seen, g.calls);
}
