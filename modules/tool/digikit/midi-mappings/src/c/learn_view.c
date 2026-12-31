/* learn_view: see learn_view.h. The module's state of the overlay is `g`. */
#include "learn_view.h"

#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/core/text.h>
#include <dk/core/time.h>
#include <dk/platform/midi.h>
#include <dk/shared/limits.h>
#include <dk/shared/keys.h>

#include "learn_screen.h"
#include "learn_steps.h"

#define VIEW_ID "learn"
#define TICK_MS 50

static struct {
    dk_ui *ui;
    uint32_t device;
    /* the header: closed, open, or closing (asked to close, the firmware has not removed it yet) */
    enum { HEADER_CLOSED, HEADER_OPEN, HEADER_CLOSING } header;
    dk_ui_view *view; /* the header, while it is open or closing */
    learn_steps steps;
    learn_screen screen;
    learn_shows shows;
    char action[DK_ACTION_LABEL_BYTES]; /* the label of the action that LEARN was started for */
} g;

/* The header of the service's state now. A state that cannot be read leaves it as it was. */
static void read_state(void)
{
    dk_midi_learn state;
    /* the header is what shows LEARN: this asking keeps it on */
    if (dk_midi_learn_show(&state) == 0)
        g.shows = learn_steps_show(&g.steps, &state, dk_time_blocks(), dk_selected_track(),
                                   dk_key_has_light(g.device, DK_KEY_NO), g.action, &g.screen);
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
    if (g.shows == LEARN_SHOWS_NOTHING && g.header == HEADER_OPEN) {
        g.header = HEADER_CLOSING;
        dk_ui_view_close(g.view);
    }
}

static void closed(void *arg)
{
    (void)arg;
    g.header = HEADER_CLOSED;
}

void learn_view_init(dk_ui *ui, uint32_t device)
{
    g.ui = ui;
    g.device = device;
    g.header = HEADER_CLOSED;
}

/* Opens the header over the LEARN that the service started with `status`. */
static int32_t show(int32_t status)
{
    if (status != 0 || g.header == HEADER_OPEN)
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
    if (g.view) {
        g.header = HEADER_OPEN;
        return 0;
    }
    /* LEARN that the user cannot see would take the presses of knobs */
    dk_midi_learn_stop();
    return DK_E_BUSY;
}

/* a header on its way out cannot show a new LEARN, and a new one must wait until it is gone */
int32_t learn_view_start(void)
{
    if (g.header == HEADER_CLOSING)
        return DK_E_BUSY;
    g.action[0] = 0;
    return show(dk_midi_learn_start());
}

int32_t learn_view_start_action(dk_param_id id, const char *label)
{
    if (g.header == HEADER_CLOSING)
        return DK_E_BUSY;
    dk_text_copy(g.action, sizeof g.action, label);
    return show(dk_midi_learn_action(&id));
}

int learn_view_is_on(void)
{
    dk_midi_learn state;
    return g.header == HEADER_OPEN && dk_midi_learn_state(&state) == 0 &&
           state.stage != DK_MIDI_LEARN_OFF;
}

int32_t learn_view_stop(void)
{
    return dk_midi_learn_stop();
}
