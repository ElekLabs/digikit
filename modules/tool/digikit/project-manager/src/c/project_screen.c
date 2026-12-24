/* project_screen: see project_screen.h. A title bar over label and value rows (the look of the INFO page): SLOT, NAME, STATE, and "NO DIGIKIT DATA" when the project has none. */
#include "project_screen.h"

#include <dk/ui/ui.h>

static void project_row(const dk_canvas *canvas, uint32_t line, const char *label,
                        const char *value)
{
    /* a label beside its value in a column as wide as the longest label; a text with no value takes the row */
    const dk_column_spec spec[2] = {{value ? DK_COLUMN_FIXED : DK_COLUMN_FLEX,
                                     value ? canvas->text_width(canvas, "STATE") : 0,
                                     value ? DK_BROWSER_TAG_GAP : 0},
                                    {DK_COLUMN_FLEX, 0, 0}};
    const dk_column_cell cell[2] = {{label, DK_ALIGN_LEFT}, {value, DK_ALIGN_LEFT}};
    const dk_column_row_view view = {0, value ? 2u : 1u, spec, cell};
    const dk_sub_canvas box =
        dk_canvas_sub(canvas, 0, DK_STRIP_TITLE_H + (int32_t)line * DK_LIST_COMPACT_PITCH,
                      (int32_t)canvas->width, DK_LIST_COMPACT_PITCH);
    dk_column_row_draw(&box.canvas, &view, 0, 0, 0);
}

void project_screen_draw(const dk_canvas *canvas, const project_screen *screen)
{
    const dk_sub_canvas top = dk_canvas_sub(canvas, 0, 0, (int32_t)canvas->width, DK_STRIP_TITLE_H);
    dk_title_bar_draw(&top.canvas, "PROJECT", 0);
    if (screen->none) {
        project_row(canvas, 0, screen->none, 0);
        return;
    }
    project_row(canvas, 0, "SLOT", screen->slot);
    project_row(canvas, 1, "NAME", screen->name);
    project_row(canvas, 2, "STATE", screen->state);
    if (screen->data[0])
        project_row(canvas, 3, screen->data, 0);
}
