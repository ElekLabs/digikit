/* learn_view: see learn_view.h. The module's state of the overlay is `g`. */
#include "learn_view.h"

#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/core/time.h>
#include <dk/platform/midi.h>
#include <dk/shared/keys.h>

#include "learn_screen.h"
#include "learn_steps.h"

#define VIEW_ID "learn"
#define TICK_MS 50

static struct {
    dk_ui *ui;
    uint32_t device;
    dk_ui_view *view; /* the header, or 0 */
    learn_steps steps;
    learn_screen screen;
    learn_shows shows;
} g;

/* The header of the service's state now. A state that cannot be read leaves it as it was. */
static void read_state(void)
{
    dk_midi_learn state;
    if (dk_midi_learn_state(&state) == 0)
        g.shows = learn_steps_show(&g.steps, &state, dk_time_blocks(), dk_selected_track(),
                                   dk_key_has_light(g.device, DK_KEY_NO), &g.screen);
}

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    if (g.shows == LEARN_SHOWS_HEADER)
        learn_screen_draw(canvas, &g.screen);
}

static void tick(void *arg)
{
    (void)arg;
    read_state();
    if (g.shows == LEARN_SHOWS_NOTHING)
        dk_ui_view_close(g.view);
}

static void closed(void *arg)
{
    (void)arg;
    g.view = 0;
    /* a header that the firmware took away leaves LEARN unseen: it ends. After the header's own close this changes nothing */
    dk_midi_learn_stop();
}

void learn_view_init(dk_ui *ui, uint32_t device)
{
    g.ui = ui;
    g.device = device;
    g.view = 0;
}

int32_t learn_view_start(void)
{
    const int32_t status = dk_midi_learn_start();
    if (status != 0 || g.view)
        return status;
    learn_steps_reset(&g.steps);
    g.shows = LEARN_SHOWS_NOTHING;
    read_state();
    const dk_ui_view_desc desc = {.size = sizeof desc,
                                  .id = VIEW_ID,
                                  .flags = DK_UI_VIEW_OVERLAY,
                                  .draw = draw,
                                  .closed = closed,
                                  .tick = tick,
                                  .tick_ms = TICK_MS};
    g.view = dk_ui_view_open(g.ui, &desc);
    if (g.view)
        return 0;
    /* LEARN that the user cannot see would take the presses of knobs */
    dk_midi_learn_stop();
    return DK_E_BUSY;
}

int learn_view_is_on(void)
{
    dk_midi_learn state;
    return g.view && dk_midi_learn_state(&state) == 0 && state.stage != DK_MIDI_LEARN_OFF;
}

int32_t learn_view_stop(void)
{
    return dk_midi_learn_stop();
}
