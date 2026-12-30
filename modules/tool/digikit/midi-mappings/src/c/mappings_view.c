/* mappings_view: see mappings_view.h. The module's state of the page is `g`. */
#include "mappings_view.h"

#include <dk/core/time.h>
#include <dk/platform/midi.h>
#include <dk/platform/shortcuts.h>

#include "learn_view.h"
#include "mapping_fill.h"
#include "menu_exit.h"

#define VIEW_ID "mappings"
#define TICK_MS 20

static struct {
    dk_ui *ui;
    menu_exit exit;
    dk_ui_view *view; /* the open view, or 0 */
    uint8_t leaving;  /* the view is asked to close for LEARN */
    mapping_page page;
    dk_scroll_text scroll;
} g;

static const mapping_page_effects effects = {
    .source = {.revision = dk_midi_revision, .list = dk_midi_list},
    .remove = dk_midi_delete,
    .learn = learn_view_start,
    .actions = {.revision = dk_shortcuts_revision, .list = dk_shortcuts_list},
    .learn_action = learn_view_start_action,
    .blocks = dk_time_blocks,
};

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

/* LEARN takes the screen: the page closes, and the menus with it. Once for each opening. */
static void leave_for_learn(void)
{
    if (!g.view || g.leaving)
        return;
    g.leaving = 1;
    dk_ui_view_close(g.view);
    menu_exit_run(&g.exit);
}

static int32_t input(void *arg, const dk_input_event *e)
{
    (void)arg;
    const int takes = menu_exit_see(&g.exit, e);
    const mapping_page_answer answer = mapping_page_key(&g.page, e);
    if (answer == MAPPING_PAGE_CLOSE)
        dk_ui_view_close(g.view);
    else if (answer == MAPPING_PAGE_LEARN)
        leave_for_learn();
    return takes || answer != MAPPING_PAGE_PASS;
}

static void closed(void *arg)
{
    (void)arg;
    g.view = 0;
    g.leaving = 0;
}

void mappings_view_init(dk_ui *ui, dk_input *input_handle, uint32_t device)
{
    g.ui = ui;
    menu_exit_init(&g.exit, input_handle, device);
    g.view = 0;
    g.leaving = 0;
}

void mappings_view_open(void *arg)
{
    (void)arg;
    if (!g.ui || g.view)
        return;
    g.scroll = dk_scroll_text_make();
    menu_exit_reset(&g.exit);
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

int32_t mappings_view_learn(void)
{
    /* asked again while the header shows LEARN: nothing changes, also not a page that the user opened since */
    if (learn_view_is_on())
        return 0;
    const int32_t status = learn_view_start();
    if (status == 0)
        leave_for_learn();
    return status;
}
