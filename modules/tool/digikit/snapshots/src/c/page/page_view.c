/* page_view: see page_view.h. */
#include "page_view.h"

#include <dk/platform/menu_exit.h>

#include "../edit/edit_view.h"
#include "../keys/slot_key_view.h"
#include "../line/header_view.h"
#include "../line/snapshot_words.h"
#include "../morph/morph_knob.h"
#include "../morph/morph_screen.h"
#include "../opened/opened_fill.h"
#include "page_menu.h"
#include "page_screen.h"
#include "snapshot_screens.h"

#define TICK_MS 100

static struct {
    dk_ui *ui;
    const snapshots_calls *calls;
    dk_ui_view *view; /* the open view, or 0 */
    snapshot_screens screens;
    dk_scroll_text scroll;
    dk_menu_exit exit;
} g;

static void draw_page(const dk_canvas *canvas)
{
    const snapshot_page *page = &g.screens.page;
    char line[SNAPSHOT_LINE_BYTES];
    snapshot_page_line(page, line);
    const char *rows[PAGE_MENU_ROWS] = {0};
    for (uint32_t i = 0; i < page->menu.count; i++)
        rows[i] = page_menu_labels[page->menu.item[i]];
    const page_screen screen = {
        page->cursor, page->on,        page->a,        page->b, page->saved,
        line,         page->menu.open, page->menu.row, rows,    page->menu.count};
    page_screen_draw(canvas, &screen);
}

static void draw_morph(const dk_canvas *canvas)
{
    const morph_page *page = &g.screens.morphing;
    morph_page_words words;
    morph_page_say(page, &words);
    const morph_screen screen = {page->a,        page->b,     page->knobs_a, page->knobs_b,
                                 words.position, words.value, words.hint};
    morph_screen_draw(canvas, &screen);
}

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    if (g.screens.morphing.open)
        draw_morph(canvas);
    else if (g.screens.opened.slot)
        opened_fill_draw(canvas, &g.screens.opened, g.calls, &g.scroll);
    else
        draw_page(canvas);
}

static void tick(void *arg)
{
    (void)arg;
    snapshot_screens_follow(&g.screens, g.calls);
}

/* EDIT of `slot` goes on over the firmware's page. A project that was never saved says so on the screen that asked; another refusal over the page below. */
static void begin_edit(uint8_t slot)
{
    const int32_t r = edit_view_begin(slot);
    if (snapshot_screens_edit_refused(&g.screens, r))
        return;
    dk_ui_view_close(g.view);
    dk_menu_exit_run(&g.exit);
    if (r != 0) {
        header_line line;
        snapshot_words_warn(snapshot_words_refusal(r), &line);
        header_view_note(&line);
    }
}

static int32_t input(void *arg, const dk_input_event *e)
{
    (void)arg;
    const int takes = dk_menu_exit_see(&g.exit, e);
    const screens_answer answer = snapshot_screens_key(&g.screens, g.calls, g.view, e);
    if (answer.what == SCREENS_CLOSE)
        dk_ui_view_close(g.view);
    else if (answer.what == SCREENS_EDIT)
        begin_edit(answer.slot);
    return takes || answer.what != SCREENS_PASS;
}

static void closed(void *arg)
{
    (void)arg;
    g.view = 0;
    snapshot_screens_close(&g.screens);
}

void page_view_init(dk_ui *ui, dk_input *input_handle, uint32_t device,
                    const snapshots_calls *calls)
{
    g.ui = ui;
    g.calls = calls;
    g.view = 0;
    snapshot_screens_init(&g.screens, &morph_knob);
    dk_menu_exit_init(&g.exit, input_handle, device);
}

void page_view_open(void *arg)
{
    (void)arg;
    if (!g.ui || g.view || edit_session_on(edit_view_session()))
        return;
    g.scroll = dk_scroll_text_make();
    snapshot_screens_open(&g.screens, g.calls);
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
    snapshot_screens_answered(&g.screens, g.calls, answer);
    return 1;
}
