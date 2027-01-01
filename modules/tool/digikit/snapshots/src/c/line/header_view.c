/* header_view: see header_view.h. The view is an overlay: it takes no key. */
#include "header_view.h"

#include <dk/ui/gen/imports.h>

#include "header_screen.h"

static struct {
    dk_ui *ui;
    dk_ui_view *view; /* while it is open or closing */
    header_state state;
    int running;
} g;

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    const header_line *line = header_state_line(&g.state);
    if (line)
        header_screen_draw(canvas, line);
}

static void closed(void *arg)
{
    (void)arg;
    header_state_closed(&g.state);
}

static void open(void)
{
    const dk_ui_view_desc desc = {.size = sizeof desc,
                                  .id = "header",
                                  .flags = DK_UI_VIEW_OVERLAY,
                                  .draw = draw,
                                  .closed = closed};
    g.view = dk_ui_view_open(g.ui, &desc);
    if (g.view)
        header_state_opened(&g.state);
}

static void tick(void *arg);

static void stop(void)
{
    if (g.running)
        dk_ui_tick(g.ui, tick, 0, 0);
    g.running = 0;
}

static void run(void)
{
    if (!g.running)
        g.running = dk_ui_tick(g.ui, tick, 0, HEADER_TICK_MS) == 0;
}

static void tick(void *arg)
{
    (void)arg;
    const header_do next = header_state_pass(&g.state);
    if (next == HEADER_OPENS)
        open();
    else if (next == HEADER_SHUTS)
        dk_ui_view_close(g.view);
    else if (next == HEADER_STOP)
        stop();
}

void header_view_init(dk_ui *ui)
{
    g.ui = ui;
}

void header_view_note(const header_line *line)
{
    header_state_note(&g.state, line);
    run();
}

void header_view_follow(header_source source)
{
    header_state_follow(&g.state, source);
    run();
}

void header_view_fini(void)
{
    header_state_clear(&g.state);
    stop();
}
