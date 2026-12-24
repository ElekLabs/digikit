/* project_view: see project_view.h. `draw` runs for every frame, so it reads the project service each time and the screen follows a save without a key. */
#include "project_view.h"

#include <dk/core/module.h>

#include "project_screen.h"

static dk_ui *ui;

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    project_screen
        screen; /* no initialiser: the module has no memset, and the draw reads only what is set here */
    screen.status = dk_project_status();
    screen.have = dk_project_current(&screen.slot, screen.name) == DK_OK;
    project_screen_draw(canvas, &screen);
}

void project_view_init(dk_ui *ui_handle)
{
    ui = ui_handle;
}

void project_view_open(void *arg)
{
    (void)arg;
    if (!ui)
        return;
    const dk_ui_view_desc desc = {.size = sizeof desc, .id = "project", .draw = draw};
    dk_ui_view_open(ui, &desc);
}
