/* slot_key_view: see slot_key_view.h. */
#include "slot_key_view.h"

#include <dk/ui/gen/imports.h>

#include "../edit/edit_view.h"
#include "../line/header_view.h"

#define TICK_MS 100

static struct {
    dk_ui *ui;
    slot_key_ports ports;
} g;

static void tick(void *arg)
{
    (void)arg;
    slot_key_tick(edit_view_session());
}

void slot_key_view_init(dk_ui *ui, int (*show_on_page)(const snapshots_answer *answer))
{
    g.ui = ui;
    g.ports = (slot_key_ports){show_on_page, header_view_note};
    dk_ui_tick(ui, tick, 0, TICK_MS);
}

void slot_key_view(uint8_t slot)
{
    snapshots_answer answer;
    slot_key(edit_view_session(), &g.ports, slot, &answer);
}

void slot_key_view_fini(void)
{
    if (g.ui)
        dk_ui_tick(g.ui, tick, 0, 0);
}
