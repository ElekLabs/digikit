/* header_view: see header_view.h. The view is an overlay: it takes no key. It closes itself when there is nothing to show. */
#include "header_view.h"

#include <dk/ui/gen/imports.h>

#include "header_screen.h"

#define NOTE_TICKS (1000 / HEADER_TICK_MS)

static struct {
    dk_ui *ui;
    dk_ui_view *view; /* while it is open or closing */
    enum { VIEW_CLOSED, VIEW_OPEN, VIEW_CLOSING } state;
    header_source source;
    header_line source_line, note;
    uint32_t note_left; /* ticks */
    int running;
} g;

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    if (g.note_left)
        header_screen_draw(canvas, &g.note);
    else if (g.source)
        header_screen_draw(canvas, &g.source_line);
}

static void closed(void *arg)
{
    (void)arg;
    g.state = VIEW_CLOSED;
}

static void show(void)
{
    if (g.state != VIEW_CLOSED)
        return;
    const dk_ui_view_desc desc = {.size = sizeof desc,
                                  .id = "header",
                                  .flags = DK_UI_VIEW_OVERLAY,
                                  .draw = draw,
                                  .closed = closed};
    g.view = dk_ui_view_open(g.ui, &desc);
    if (g.view)
        g.state = VIEW_OPEN;
}

static void stop(void)
{
    if (g.running)
        dk_ui_tick(g.ui, 0, 0, 0);
    g.running = 0;
}

static void tick(void *arg);

static void run(void)
{
    if (!g.running)
        g.running = dk_ui_tick(g.ui, tick, 0, HEADER_TICK_MS) == 0;
}

static void tick(void *arg)
{
    (void)arg;
    if (g.note_left)
        g.note_left--;
    if (g.source && !g.source(&g.source_line))
        g.source = 0;
    if (g.note_left || g.source) {
        show();
        return;
    }
    if (g.state == VIEW_OPEN) {
        g.state = VIEW_CLOSING;
        dk_ui_view_close(g.view);
    }
    if (g.state == VIEW_CLOSED)
        stop();
}

void header_view_init(dk_ui *ui)
{
    g.ui = ui;
}

void header_view_note(const header_line *line)
{
    g.note = *line;
    g.note_left = NOTE_TICKS + 1; /* the first pass of the timer shows it */
    run();
}

void header_view_follow(header_source source)
{
    g.source = source;
    g.source_line = (header_line){0, {0}, {0}};
    run();
}

void header_view_fini(void)
{
    g.note_left = 0;
    g.source = 0;
    stop();
}
