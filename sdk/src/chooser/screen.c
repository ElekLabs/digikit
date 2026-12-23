/* The chooser screen of a module (screen.h): the view's callbacks over the chooser view component of the system package. The cursor, the window, the panel, the INFO page, the key routing and the drawing
   are the component's (<dk/ui/controls/chooser_view.h>); the flow's rows and events are chooser.c's. This file keeps the view and the state, and nothing else. */
#include "screen.h"

dk_chooser_view dk_chooser_screen_state;
static dk_ui_view *g_view;
/* The view the module closed and that is not gone yet. The pool closes a view that a key press asked to close when that key is released, so the view can outlive `close`: its `closed` call comes later,
   after a new view may be open. Each view carries a number (its `arg`), so a late `closed` tells its view from the next one. */
static uintptr_t g_open_id, g_last_id, g_gone_id;
static void (*g_then)(void *arg);
static void *g_then_arg;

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

/* The view is gone. When `close` asked for it, the `then` of that call runs now; when the system closed it (a page key), the flow is told. A view that `close` closed earlier than the one open now is
   told apart by its number: it never reaches the flow of the new one. */
static void closed(void *arg)
{
    uintptr_t id = (uintptr_t)arg;
    void (*then)(void *) = 0;
    void *then_arg = 0;
    if (id == g_gone_id) {
        then = g_then;
        then_arg = g_then_arg;
        g_then = 0;
        g_then_arg = 0;
        g_gone_id = 0;
        if (then)
            then(then_arg);
        return;
    }
    if (id == g_open_id && g_view) {
        const dk_chooser_events *ev =
            dk_chooser_screen_state.lv[dk_chooser_screen_state.shown].events;
        g_view = 0;
        if (ev && ev->closed)
            ev->closed(ev->arg);
    }
}

static dk_ui_view_desc view_desc = {
    sizeof(dk_ui_view_desc), "sdk.chooser", 0, draw, input, closed, 0, 0, 0};

int32_t dk_chooser_screen_open(dk_ui *ui, const char *title)
{
    int32_t rc;
    if (!ui)
        return DK_E_MISSING;
    if (g_view)
        return DK_OK;
    g_open_id = ++g_last_id;
    view_desc.arg = (void *)g_open_id;
    g_view = dk_ui_view_open(ui, &view_desc);
    if (!g_view)
        return DK_E_NOMEM;
    rc = dk_chooser_view_attach(&dk_chooser_screen_state, g_view, title);
    if (rc != DK_OK) /* nothing half made: the view goes and the next open starts again */
        dk_chooser_screen_close(0, 0);
    return rc;
}

void dk_chooser_screen_close(void (*then)(void *arg), void *arg)
{
    dk_ui_view *v = g_view;
    if (!v) {
        if (then)
            then(arg);
        return;
    }
    g_view = 0;
    g_gone_id = g_open_id;
    g_then = then;
    g_then_arg = arg;
    dk_ui_view_close(v); /* `closed` runs here when the view never reached the stack, or later */
}

int32_t dk_chooser_screen_is_open(void)
{
    return g_view != 0;
}
