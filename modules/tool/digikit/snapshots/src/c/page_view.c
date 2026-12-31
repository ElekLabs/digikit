/* page_view: see page_view.h. */
#include "page_view.h"

#include <dk/core/status.h>
#include <dk/platform/menu_exit.h>

#include "edit_view.h"
#include "header_view.h"
#include "page_screen.h"
#include "slot_key.h"
#include "snapshot_page.h"
#include "snapshot_words.h"

#define TICK_MS 100

static struct {
    dk_ui *ui;
    const snapshots_calls *calls;
    dk_ui_view *view; /* the open view, or 0 */
    uint32_t kit;     /* of the last load: another pattern shows another one as on */
    snapshot_page page;
    dk_menu_exit exit;
} g;

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    char line[SNAPSHOT_LINE_BYTES];
    snapshot_page_line(&g.page, line);
    const page_screen screen = {g.page.cursor, g.page.on, g.page.saved, line, g.page.menu};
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

/* EDIT goes on over the firmware's page. A project that was never saved says so here; another refusal over the page below. */
static void begin_edit(void)
{
    const int32_t r = edit_view_begin(g.page.cursor);
    if (r == DK_E_SET_OFF) {
        snapshot_page_say(&g.page, snapshot_words_refusal(r));
        return;
    }
    dk_ui_view_close(g.view);
    dk_menu_exit_run(&g.exit);
    if (r != 0) {
        header_line line;
        snapshot_words_warn(snapshot_words_refusal(r), &line);
        header_view_note(&line);
    }
}

static void put_back(void)
{
    const int32_t r = snapshots_off(g.calls);
    snapshot_page_load(&g.page, g.calls);
    snapshot_page_say(&g.page, r != 0 ? snapshot_words_refusal(r) : 0);
}

static int32_t input(void *arg, const dk_input_event *e)
{
    (void)arg;
    const int takes = dk_menu_exit_see(&g.exit, e);
    const enum snapshot_page_answer answer = snapshot_page_key(&g.page, e);
    if (answer == SNAPSHOT_PAGE_CLOSE)
        dk_ui_view_close(g.view);
    else if (answer == SNAPSHOT_PAGE_SET)
        slot_key(g.page.cursor);
    else if (answer == SNAPSHOT_PAGE_EDIT)
        begin_edit();
    else if (answer == SNAPSHOT_PAGE_PUT_BACK)
        put_back();
    return takes || answer != SNAPSHOT_PAGE_PASS;
}

static void closed(void *arg)
{
    (void)arg;
    g.view = 0;
}

void page_view_init(dk_ui *ui, dk_input *input_handle, uint32_t device,
                    const snapshots_calls *calls)
{
    g.ui = ui;
    g.calls = calls;
    g.view = 0;
    dk_menu_exit_init(&g.exit, input_handle, device);
}

void page_view_open(void *arg)
{
    (void)arg;
    if (!g.ui || g.view || edit_view_on())
        return;
    g.kit = g.calls->kit();
    snapshots_settle(g.calls);
    snapshot_page_open(&g.page, g.calls);
    dk_menu_exit_reset(&g.exit);
    const dk_ui_view_desc desc = {.size = sizeof desc,
                                  .id = "snapshots",
                                  .draw = draw,
                                  .input = input,
                                  .closed = closed,
                                  .tick = tick,
                                  .tick_ms = TICK_MS};
    g.view = dk_ui_view_open(g.ui, &desc);
}

int page_view_show(const snapshots_answer *answer)
{
    if (!g.view)
        return 0;
    snapshot_page_load(&g.page, g.calls);
    snapshot_page_chord(&g.page, answer->slot);
    /* on and off show in the line of the place; what the line cannot say is said in its place */
    if (answer->missing || answer->said == SNAPSHOTS_EMPTY || answer->said == SNAPSHOTS_BROKEN ||
        answer->said == SNAPSHOTS_REFUSED) {
        header_line line;
        snapshot_words_answer(answer, &line);
        snapshot_page_say(&g.page, line.words);
    }
    return 1;
}
