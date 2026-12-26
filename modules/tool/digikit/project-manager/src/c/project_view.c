/* project_view: see project_view.h. `draw` runs for every frame, so it reads the project service each time and the screen follows a save without a key. */
#include "project_view.h"

#include <dk/core/module.h>

#include "project_fill.h"

static dk_ui *ui;

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    /* no initialisers: the module has no memset; project_fill sets what the draw reads */
    project_screen screen;
    char title[PROJECT_LINE_MAX];
    uint8_t name[PROJECT_NAME_BYTES];
    uint32_t slot;
    const uint32_t status = dk_project_status();
    const int have = dk_project_current(&slot, name) == DK_OK;
    project_fill(&screen, title, have, slot, name, status);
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
