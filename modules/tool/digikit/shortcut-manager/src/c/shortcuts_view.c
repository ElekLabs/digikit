/* shortcuts_view: see shortcuts_view.h. The module's one state is `g`. */
#include "shortcuts_view.h"

#include <dk/platform/bindings.h>
#include <dk/platform/input_event.h>
#include <dk/platform/shortcuts.h>

#include "page_lists.h"
#include "shortcuts_fill.h"

#define VIEW_ID "shortcuts"
#define TICK_MS 20 /* how soon the recorded keys show */

static struct {
    dk_ui *ui;
    uint32_t device;
    dk_ui_view *view; /* the open view, or 0 */
    shortcut_page page;
    page_lists lists;
    dk_scroll_text scroll; /* the selected row's label, when it does not fit */
} g;

static int32_t list_actions(dk_shortcut_entry *out, uint32_t max)
{
    out[0].size = sizeof out[0];
    return dk_shortcuts_list(0, out, max);
}

static int32_t capture_result(dk_shortcut_capture *out)
{
    out->size = sizeof *out;
    return dk_shortcuts_capture_result(out);
}

static void answered(void *arg, int32_t yes)
{
    if (shortcut_page_answer(&g.page, (uint32_t)(uintptr_t)arg, yes) && g.view)
        page_lists_follow(&g.lists, &g.page);
}

static int32_t confirm(const char *title, const char *text, uint32_t opening)
{
    return dk_ui_confirm(g.ui, title, text, answered, (void *)(uintptr_t)opening);
}

static const shortcut_effects effects = {
    .revision = dk_shortcuts_revision,
    .list = list_actions,
    .stores = dk_bindings_stores,
    .capture = dk_shortcuts_capture,
    .capture_result = capture_result,
    .capture_cancel = dk_shortcuts_capture_cancel,
    .rebind = dk_bindings_rebind,
    .reset = dk_bindings_reset,
    .confirm = confirm,
};

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    shortcuts_shown shown;
    shortcuts_fill(&shown, &g.page, &g.lists, &g.scroll);
    shortcuts_screen_draw(canvas, &shown.screen);
}

static void tick(void *arg)
{
    (void)arg;
    if (shortcut_page_poll(&g.page))
        page_lists_follow(&g.lists, &g.page);
}

static int32_t input(void *arg, const dk_input_event *e)
{
    (void)arg;
    const int what = page_lists_key(&g.lists, &g.page, e);
    if (what == SHORTCUT_CLOSE)
        dk_ui_view_close(g.view);
    return what != SHORTCUT_PASS;
}

static void closed(void *arg)
{
    (void)arg;
    shortcut_page_close(&g.page);
    g.view = 0;
}

void shortcuts_view_init(dk_ui *ui, uint32_t device)
{
    g.ui = ui;
    g.device = device;
    g.view = 0;
}

void shortcuts_view_open(void *arg)
{
    (void)arg;
    if (!g.ui || g.view)
        return;
    shortcut_page_open(&g.page, &effects, g.device);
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
        page_lists_open(&g.lists, g.view, &g.page);
}
