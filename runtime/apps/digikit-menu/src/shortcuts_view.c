/* The SHORTCUTS page's view (shortcuts_view.h). One view at a time: `g_view` points at the arena block that holds the view's state, or is NULL (menu_view.h). */
#include <dk/platform/ui.h>
#include <dk/platform/input_event.h>
#include <dk/core/time.h>
#include <dk/ui/ui.h>
#include "dkm_browser.h"
#include "dksp_page.h"
#include "shortcuts_draw.h"
#include "shortcuts_view.h"
#include "menu_view.h"

#define VIEW_ID "shortcuts" /* the view's identity for this module (dk_ui_view_desc.id) */

typedef struct shortcuts_state {
    menu_view view;
    dksp_page *page;
    shortcuts_screen screen;
} shortcuts_state;

static menu_view *g_view;

/* What happened outside the page (a module that came or went, the chord the service captured) is taken on a redraw, then drawn. */
static void view_draw(void *arg, const dk_canvas *c)
{
    shortcuts_state *s = arg;
    dksp_page_poll(s->page);
    shortcuts_draw(c, &s->screen, s->page);
}

static void view_release(menu_view *v)
{
    shortcuts_state *s = (shortcuts_state *)v;
    dksp_page_close(s->page);
    dkm_mem_free(s);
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
    s->page = dksp_page_open(&why);
    if (!s->page) {
        dkm_mem_free(s);
        if (why == DK_E_CONTRACT)
            return SHORTCUTS_TOO_OLD;
        return why == DK_E_MISSING ? SHORTCUTS_NO_SERVICE : SHORTCUTS_NO_ROOM;
    }
    s->view.handle = 0;
    s->view.release = view_release;
    shortcuts_screen_init(&s->screen);
    if (!menu_view_open(ui, &s->view, &g_view, VIEW_ID, view_draw, view_input)) {
        view_release(&s->view);
        return SHORTCUTS_NO_ROOM;
    }
    dksp_page_connect(s->page,
                      s->view.handle); /* the chords of the page's list go to the view pool */
    return SHORTCUTS_OPENED;
}

void shortcuts_view_close(void)
{
    menu_view_close(g_view);
}
