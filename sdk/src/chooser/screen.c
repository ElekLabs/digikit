/* The chooser screen of a module (screen.h): the view's callbacks over the chooser view component of the system package. The cursor, the window, the panel, the INFO page, the key routing and the drawing
   are the component's (<dk/ui/controls/chooser_view.h>); the flow's rows and events are chooser.c's. This file keeps the view and the state, and nothing else. */
#include "screen.h"

dk_chooser_view dk_chooser_screen_state;
static dk_ui_view *g_view;
/* The pool closes a view that a key press asked to close when that key is released, so the view can outlive `close`: its `closed` call comes later, after a new view may be open. Each view carries a
   number (its `arg`), so a late `closed` tells its view from the next one. */
static uintptr_t g_open_id, g_last_id;
static void (*g_system_closed)(void); /* what `open` was given, for a view that the system closes */

/* The one owner of a close that waits for its view to go. It holds at most one `then`, which is run or cancelled, never overwritten. */
static struct pending_close {
    uintptr_t id; /* the view that must go; 0: nothing waits */
    dk_chooser_screen_then *then;
    const void *arg;
    int32_t result;
} g_pending;

static void pending_cancel(void)
{
    g_pending.id = 0;
    g_pending.then = 0;
}

/* Empties the owner first: `then` may open a view and close it again. */
static void pending_run(void)
{
    dk_chooser_screen_then *then = g_pending.then;
    const void *arg = g_pending.arg;
    int32_t result = g_pending.result;
    pending_cancel();
    if (then)
        then(arg, result);
}

static void draw(void *arg, const dk_canvas *c)
{
    (void)arg;
    dk_chooser_view_draw(&dk_chooser_screen_state, c);
}

static int32_t input(void *arg, const dk_input_event *e)
{
    (void)arg;
    return dk_chooser_view_input(&dk_chooser_screen_state, e);
}

/* The view is gone. When `close` asked for it, the `then` of that call runs now; when the system closed the view that is open (a page key), the flow is told. */
static void closed(void *arg)
{
    uintptr_t id = (uintptr_t)arg;
    if (id == g_pending.id) {
        pending_run();
        return;
    }
    if (id == g_open_id && g_view) {
        g_view = 0;
        if (g_system_closed)
            g_system_closed();
    }
}

static dk_ui_view_desc view_desc = {
    sizeof(dk_ui_view_desc), "sdk.chooser", 0, draw, input, closed, 0, 0, 0};

int32_t dk_chooser_screen_open(dk_ui *ui, const char *title, void (*system_closed)(void))
{
    int32_t rc;
    if (!ui)
        return DK_E_MISSING;
    if (g_view)
        return DK_OK;
    g_system_closed = system_closed;
    g_open_id = ++g_last_id;
    view_desc.arg = (void *)g_open_id;
    g_view = dk_ui_view_open(ui, &view_desc);
    if (!g_view)
        return DK_E_NOMEM;
    rc = dk_chooser_view_attach(&dk_chooser_screen_state, g_view, title);
    if (rc != DK_OK) { /* nothing half made: the view goes and the next open starts again */
        dk_ui_view *v = g_view;
        g_view = 0;
        dk_ui_view_close(v);
    }
    return rc;
}

void dk_chooser_screen_close(dk_chooser_screen_then *then, const void *arg, int32_t result)
{
    dk_ui_view *v = g_view;
    uintptr_t id = g_open_id;
    g_view = 0;
    /* An older close that still waits is told now, before this one; its view can still be on the stack then (it takes YES held while the list opens again), and its `then` runs once, never after fini. */
    while (g_pending.id)
        pending_run();
    if (!v) {
        if (then)
            then(arg, result);
        return;
    }
    g_pending.id = id;
    g_pending.then = then;
    g_pending.arg = arg;
    g_pending.result = result;
    dk_ui_view_close(v); /* `closed` runs here when the view never reached the stack, or later */
}

void dk_chooser_screen_fini(void)
{
    pending_cancel();
    dk_chooser_screen_close(0, 0, 0);
    pending_cancel();
}

int32_t dk_chooser_screen_is_open(void)
{
    return g_view != 0;
}
