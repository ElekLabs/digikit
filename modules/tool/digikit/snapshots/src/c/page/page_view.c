/* page_view: see page_view.h. */
#include "page_view.h"

#include <dk/core/status.h>
#include <dk/platform/menu_exit.h>

#include "../edit/edit_view.h"
#include "../keys/slot_key_view.h"
#include "../line/header_view.h"
#include "../line/snapshot_words.h"
#include "../opened/opened_screen.h"
#include "../snapshot/saved_place.h"
#include "page_changes.h"
#include "page_menu.h"
#include "page_screen.h"
#include "snapshot_page.h"

#define TICK_MS 100

static struct {
    dk_ui *ui;
    const snapshots_calls *calls;
    dk_ui_view *view; /* the open view, or 0 */
    uint32_t kit;     /* of the last load: another pattern shows another one as on */
    snapshot_page page;
    opened_snapshot opened;
    snapshot_clipboard clipboard; /* lives as long as the module */
    dk_scroll_text scroll;
    dk_menu_exit exit;
} g;

static void draw_page(const dk_canvas *canvas)
{
    char line[SNAPSHOT_LINE_BYTES];
    snapshot_page_line(&g.page, line);
    const char *rows[PAGE_MENU_ROWS] = {0};
    for (uint32_t i = 0; i < g.page.menu.count; i++)
        rows[i] = page_menu_labels[g.page.menu.item[i]];
    const page_screen screen = {g.page.cursor,    g.page.on,       g.page.saved, line,
                                g.page.menu.open, g.page.menu.row, rows,         g.page.menu.count};
    page_screen_draw(canvas, &screen);
}

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    if (g.opened.slot)
        opened_screen_draw(canvas, &g.opened, g.calls, &g.scroll);
    else
        draw_page(canvas);
}

static void load(void)
{
    snapshot_page_load(&g.page, g.calls);
    opened_snapshot_load(&g.opened, g.calls);
}

static void tick(void *arg)
{
    (void)arg;
    const uint32_t kit = g.calls->kit();
    if (kit != g.kit) {
        g.kit = kit;
        load();
    }
}

/* EDIT of `slot` goes on over the firmware's page. A project that was never saved says so on the screen that asked; another refusal over the page below. */
static void begin_edit(uint8_t slot)
{
    const int32_t r = edit_view_begin(slot);
    if (g.opened.slot && r == DK_E_SET_OFF) {
        opened_snapshot_say(&g.opened, snapshot_words_refusal(r));
        return;
    }
    if (snapshot_page_edit_refused(&g.page, r))
        return;
    dk_ui_view_close(g.view);
    dk_menu_exit_run(&g.exit);
    if (r != 0) {
        header_line line;
        snapshot_words_warn(snapshot_words_refusal(r), &line);
        header_view_note(&line);
    }
}

/* REMOVE of the knob that the menu was opened on. */
static void remove_knob(void)
{
    const int32_t r = saved_place_remove(g.calls, g.opened.slot, &g.opened.target);
    load();
    if (r != 0)
        opened_snapshot_say(&g.opened, snapshot_words_refusal(r));
}

/* A key on the opened snapshot; 0 when it is not the screen's. */
static int opened_input(const dk_input_event *e)
{
    const opened_answer answer = opened_snapshot_key(&g.opened, e);
    if (answer == OPENED_BACK) {
        opened_snapshot_close(&g.opened);
        snapshot_page_load(&g.page, g.calls);
    } else if (answer == OPENED_EDIT) {
        begin_edit(g.opened.slot);
    } else if (answer == OPENED_REMOVE) {
        remove_knob();
    }
    return answer != OPENED_PASS;
}

/* What a key does to the place under the cursor; 0 for an answer that is none. A table: a chain over the answers becomes a jump table, which a module may not
   hold. */
typedef void change_fn(snapshot_page *page, const snapshots_calls *calls);
static change_fn *const changes[] = {[SNAPSHOT_PAGE_COPY] = snapshot_page_copy,
                                     [SNAPSHOT_PAGE_PASTE] = snapshot_page_paste,
                                     [SNAPSHOT_PAGE_CLEAR] = snapshot_page_clear,
                                     [SNAPSHOT_PAGE_PUT_BACK] = snapshot_page_put_back};

/* A key on the page of the 16; 0 when it is not the page's. */
static int page_input(const dk_input_event *e)
{
    const enum snapshot_page_answer answer = snapshot_page_key(&g.page, e);
    if (answer == SNAPSHOT_PAGE_CLOSE)
        dk_ui_view_close(g.view);
    else if (answer == SNAPSHOT_PAGE_OPEN)
        opened_snapshot_open(&g.opened, g.calls, g.view, g.page.cursor);
    else if (answer == SNAPSHOT_PAGE_EDIT)
        begin_edit(g.page.cursor);
    else if ((uint32_t)answer < sizeof changes / sizeof changes[0] && changes[answer])
        changes[answer](&g.page, g.calls);
    return answer != SNAPSHOT_PAGE_PASS;
}

static int32_t input(void *arg, const dk_input_event *e)
{
    (void)arg;
    const int takes = dk_menu_exit_see(&g.exit, e);
    const int used = g.opened.slot ? opened_input(e) : page_input(e);
    return takes || used;
}

static void closed(void *arg)
{
    (void)arg;
    g.view = 0;
    opened_snapshot_close(&g.opened);
}

void page_view_init(dk_ui *ui, dk_input *input_handle, uint32_t device,
                    const snapshots_calls *calls)
{
    g.ui = ui;
    g.calls = calls;
    g.view = 0;
    g.opened.slot = 0;
    knob_list_clear(&g.clipboard.knobs);
    dk_menu_exit_init(&g.exit, input_handle, device);
}

void page_view_open(void *arg)
{
    (void)arg;
    if (!g.ui || g.view || edit_session_on(edit_view_session()))
        return;
    g.kit = g.calls->kit();
    g.scroll = dk_scroll_text_make();
    snapshot_page_open(&g.page, g.calls, &g.clipboard);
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
    snapshot_page_answered(&g.page, g.calls, answer);
    if (g.opened.slot) {
        /* the list shows no on or off: the heading says what the key did */
        header_line line;
        snapshot_words_answer(answer, &line);
        opened_snapshot_chord(&g.opened);
        opened_snapshot_load(&g.opened, g.calls);
        opened_snapshot_say(&g.opened, line.words);
    }
    return 1;
}
