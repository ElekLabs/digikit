/* The SHORTCUTS page's view (shortcuts_view.h). One view at a time: `g_view` points at the arena block that holds the view's state, or is NULL. */
#include <stddef.h>
#include <dk/platform/ui.h>
#include <dk/platform/input_event.h>
#include <dk/core/time.h>
#include <dk/ui/ui.h>
#include "dkm_browser.h"
#include "dksp_page.h"
#include "shortcuts_draw.h"
#include "shortcuts_view.h"

#define VIEW_ID "shortcuts" /* the view's identity for this module (dk_ui_view_desc.id) */
#define ASK_TICK_MS 20      /* how soon a confirm the page asked for opens */

typedef struct shortcuts_state {
    dksp_page *page;
    dk_ui_view *handle;
    shortcuts_screen screen;
    dk_ui *ui;
    /* The confirm the page asked for while it was drawn: it opens on the next tick, as no window may be pushed from a draw. */
    char title[32], text[32];
    uint8_t ask;
} shortcuts_state;

static shortcuts_state *g_view;

static void copy_line(char *out, uint32_t size, const char *line)
{
    uint32_t n = 0;
    for (; line[n] && n + 1 < size; n++)
        out[n] = line[n];
    out[n] = 0;
}

/* The page's confirm (dksp_ask): kept for the tick. */
static int32_t view_ask(const char *title, const char *text)
{
    if (!g_view)
        return -1;
    copy_line(g_view->title, sizeof g_view->title, title);
    copy_line(g_view->text, sizeof g_view->text, text);
    g_view->ask = 1;
    return 0;
}

/* The answer names the page it was asked for: the view may be gone, and another one open. */
static void view_answered(void *arg, int32_t yes)
{
    dksp_page_answer((uint32_t)(uintptr_t)arg, yes ? DKSP_ANSWER_YES : DKSP_ANSWER_NO);
}

static void view_tick(void *arg)
{
    shortcuts_state *s = arg;
    if (!s->ask)
        return;
    s->ask = 0;
    uint32_t opening = dksp_page_opening();
    if (dk_ui_confirm(s->ui, s->title, s->text, view_answered, (void *)(uintptr_t)opening) != 0)
        dksp_page_answer(opening, DKSP_ANSWER_UNASKED);
}

/* What happened outside the page (a module that came or went, the chord the service captured) is taken on a redraw, then drawn. */
static void view_draw(void *arg, const dk_canvas *c)
{
    shortcuts_state *s = arg;
    dksp_page_poll(s->page);
    shortcuts_draw(c, &s->screen, s->page);
}

static void view_released(void *arg)
{
    shortcuts_state *s = arg;
    dksp_page_close(s->page);
    dkm_mem_free(s);
    g_view = 0;
}

/* A key or a turn goes to the page; the view acts on what it answers. */
static int32_t view_input(void *arg, const dk_input_event *ev)
{
    shortcuts_state *s = arg;
    switch (dksp_page_input(s->page, dk_time_blocks(), ev->kind, ev->control, ev->flags, ev->delta,
                            ev->coarse)) {
    case DKSP_INPUT_CLOSE:
        shortcuts_view_close();
        return 1;
    case DKSP_INPUT_UNHANDLED:
        return 0;
    default:
        return 1;
    }
}

int shortcuts_view_open(dk_ui *ui)
{
    if (g_view)
        return SHORTCUTS_OPENED;
    shortcuts_state *s = dkm_mem_alloc(sizeof *s);
    if (!s)
        return SHORTCUTS_NO_ROOM;
    int32_t why = 0;
    s->page = dksp_page_open(&why, view_ask);
    if (!s->page) {
        dkm_mem_free(s);
        if (why == DK_E_CONTRACT)
            return SHORTCUTS_TOO_OLD;
        return why == DK_E_MISSING ? SHORTCUTS_NO_SERVICE : SHORTCUTS_NO_ROOM;
    }
    s->handle = 0;
    s->ui = ui;
    s->ask = 0;
    shortcuts_screen_init(&s->screen);
    dk_ui_view_desc desc = {sizeof desc,   VIEW_ID, 0,         view_draw,  view_input,
                            view_released, s,       view_tick, ASK_TICK_MS};
    s->handle = dk_ui_view_open(ui, &desc);
    if (!s->handle) {
        dksp_page_close(s->page);
        dkm_mem_free(s);
        return SHORTCUTS_NO_ROOM;
    }
    dksp_page_connect(s->page, s->handle); /* the chords of the page's list go to the view pool */
    g_view = s;
    return SHORTCUTS_OPENED;
}

void shortcuts_view_close(void)
{
    if (g_view && g_view->handle)
        dk_ui_view_close(g_view->handle);
}
