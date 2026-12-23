/* The chooser screen of a module (screen.h): the view's callbacks over the chooser view component of the system package. The cursor, the window, the panel, the INFO page, the key routing and the drawing
   are the component's (<dk/ui/controls/chooser_view.h>); the flow's rows and events are chooser.c's. This file keeps the view and the state, and nothing else. */
#include "screen.h"

dk_chooser_view dk_chooser_screen_state;
static dk_ui_view *g_view;
static int32_t g_closing; /* `close` is running: the view's closed call is ours */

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

/* The system closed the view (a page key): the flow is told, unless `close` was the cause. */
static void closed(void *arg)
{
    const dk_chooser_events *ev = dk_chooser_screen_state.lv[dk_chooser_screen_state.shown].events;
    (void)arg;
    g_view = 0;
    if (!g_closing && ev && ev->closed)
        ev->closed(ev->arg);
}

static const dk_ui_view_desc view_desc = {
    sizeof(dk_ui_view_desc), "sdk.chooser", 0, draw, input, closed, 0, 0, 0};

int32_t dk_chooser_screen_open(dk_ui *ui, const char *title)
{
    int32_t rc;
    if (!ui)
        return DK_E_MISSING;
    if (g_view)
        return DK_OK;
    g_view = dk_ui_view_open(ui, &view_desc);
    if (!g_view)
        return DK_E_NOMEM;
    rc = dk_chooser_view_attach(&dk_chooser_screen_state, g_view, title);
    if (rc != DK_OK) { /* nothing half made: the view goes and the next open starts again */
        g_closing = 1;
        dk_ui_view_close(g_view);
        g_closing = 0;
        g_view = 0;
    }
    return rc;
}

void dk_chooser_screen_close(void)
{
    if (!g_view)
        return;
    g_closing = 1;
    dk_ui_view_close(g_view);
    g_closing = 0;
    g_view = 0;
}

int32_t dk_chooser_screen_is_open(void)
{
    return g_view != 0;
}
