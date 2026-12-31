/* page_view: see page_view.h. */
#include "page_view.h"

#include "page_screen.h"
#include "snapshot_page.h"

#define TICK_MS 100

static struct {
    dk_ui *ui;
    const snapshots_calls *calls;
    dk_ui_view *view; /* the open view, or 0 */
    uint32_t kit;     /* of the last load: another pattern shows another one as on */
    snapshot_page page;
} g;

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    char line[SNAPSHOT_LINE_BYTES];
    snapshot_page_line(&g.page, line);
    const page_screen screen = {g.page.cursor, g.page.on, g.page.saved, line};
    page_screen_draw(canvas, &screen);
}

static void tick(void *arg)
{
    (void)arg;
    const uint32_t kit = g.calls->kit();
    if (kit != g.kit) {
        g.kit = kit;
        snapshot_page_load(&g.page, g.calls);
    }
}

static int32_t input(void *arg, const dk_input_event *e)
{
    (void)arg;
    const enum snapshot_page_answer answer = snapshot_page_key(&g.page, e);
    if (answer == SNAPSHOT_PAGE_CLOSE)
        dk_ui_view_close(g.view);
    return answer != SNAPSHOT_PAGE_PASS;
}

static void closed(void *arg)
{
    (void)arg;
    g.view = 0;
}

void page_view_init(dk_ui *ui, const snapshots_calls *calls)
{
    g.ui = ui;
    g.calls = calls;
    g.view = 0;
}

void page_view_open(void *arg)
{
    (void)arg;
    if (!g.ui || g.view)
        return;
    g.kit = g.calls->kit();
    snapshots_settle(g.calls);
    snapshot_page_open(&g.page, g.calls);
    const dk_ui_view_desc desc = {.size = sizeof desc,
                                  .id = "snapshots",
                                  .draw = draw,
                                  .input = input,
                                  .closed = closed,
                                  .tick = tick,
                                  .tick_ms = TICK_MS};
    g.view = dk_ui_view_open(g.ui, &desc);
}
