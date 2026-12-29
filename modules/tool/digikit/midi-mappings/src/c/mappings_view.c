/* mappings_view: see mappings_view.h. The module's state of the page is `g`. */
#include "mappings_view.h"

#include <dk/core/time.h>
#include <dk/input/gen/imports.h>
#include <dk/platform/midi.h>
#include <dk/shared/keys.h>

#include "learn_view.h"
#include "mapping_fill.h"

#define VIEW_ID "mappings"
#define TICK_MS 20

static struct {
    dk_ui *ui;
    dk_input *input;
    uint32_t device;
    dk_ui_view *view; /* the open view, or 0 */
    mapping_page page;
    dk_scroll_text scroll;
} g;

static const mapping_page_effects effects = {
    .source = {.revision = dk_midi_revision, .list = dk_midi_list},
    .remove = dk_midi_delete,
    .learn = learn_view_start,
    .blocks = dk_time_blocks,
};

/* LEARN works on the page of the firmware, so the whole flow closes: SETTINGS closes the DIGIKIT menu and the menu that holds it, back to the page the user came from. */
static void leave_menus(void)
{
    const uint32_t key = dk_key_code(g.device, DK_KEY_SETTINGS);
    if (g.input && key) {
        dk_input_key(g.input, key, 1);
        dk_input_key(g.input, key, 0);
    }
}

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    mapping_fill_draw(canvas, &g.page, &g.scroll);
}

static void tick(void *arg)
{
    (void)arg;
    mapping_page_poll(&g.page);
}

static int32_t input(void *arg, const dk_input_event *e)
{
    (void)arg;
    const mapping_page_answer answer = mapping_page_key(&g.page, e);
    if (answer == MAPPING_PAGE_CLOSE || answer == MAPPING_PAGE_LEARN)
        dk_ui_view_close(g.view);
    if (answer == MAPPING_PAGE_LEARN)
        leave_menus();
    return answer != MAPPING_PAGE_PASS;
}

static void closed(void *arg)
{
    (void)arg;
    g.view = 0;
}

void mappings_view_init(dk_ui *ui, dk_input *input_handle, uint32_t device)
{
    g.ui = ui;
    g.input = input_handle;
    g.device = device;
    g.view = 0;
}

void mappings_view_open(void *arg)
{
    (void)arg;
    if (!g.ui || g.view)
        return;
    g.scroll = dk_scroll_text_make();
    const dk_ui_view_desc desc = {.size = sizeof desc,
                                  .id = VIEW_ID,
                                  .draw = draw,
                                  .input = input,
                                  .closed = closed,
                                  .tick = tick,
                                  .tick_ms = TICK_MS};
    g.view = dk_ui_view_open(g.ui, &desc);
    if (g.view)
        mapping_page_open(&g.page, &effects, g.view);
}
