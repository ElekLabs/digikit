/* hint_view: see hint_view.h. `draw` reads the active track for every frame. */
#include "hint_view.h"

#include "active_track.h"
#include "hint_screen.h"
#include "track_text.h"

static dk_ui *ui;
static const track_names *names;
static dk_ui_view *view;

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    const uint32_t track = active_track_or_first();
    char line[TRACK_TEXT_LINE_MAX];
    track_text_line(line, track, track_names_name_of(names, track));
    const hint_screen screen = {line};
    hint_screen_draw(canvas, &screen);
}

void hint_view_init(dk_ui *ui_handle, const track_names *track_names_state)
{
    ui = ui_handle;
    names = track_names_state;
    view = 0;
}

void hint_view_show(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    if (!ui || active_track() < 0)
        return; /* no project: there is no track to show */
    const dk_ui_view_desc desc = {
        .size = sizeof desc, .id = "hint", .flags = DK_UI_VIEW_OVERLAY, .draw = draw};
    view = dk_ui_view_open(ui, &desc);
}

void hint_view_hide(void *arg, uint32_t index)
{
    (void)index;
    (void)arg;
    dk_ui_view_close(view); /* a handle that is closed already does nothing */
    view = 0;
}
