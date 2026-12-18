/* project_screen: see project_screen.h. Layout for 128 x 64 in the stock font: the title, the project line, the state line, a line of rows, the key line.
 * `draw` runs for every frame, so it reads the project service each time and the screen follows a save without a key. */
#include "project_screen.h"

#include "project_text.h"

#define MARGIN 4
#define GLYPH_H 6
#define LINE_GAP 6 /* between the text rows */
#define TITLE_Y 0
#define PROJECT_Y (GLYPH_H + 8)
#define STATE_Y (PROJECT_Y + GLYPH_H + LINE_GAP)
#define DATA_Y                                                                                     \
    (STATE_Y + GLYPH_H + LINE_GAP + GLYPH_H +                                                      \
     LINE_GAP) /* line 4: one row is left empty below the state */

static dk_ui *ui;

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    canvas->text(canvas, MARGIN, TITLE_Y, "PROJECT");
    uint32_t slot = 0;
    uint8_t name[PROJECT_NAME_BYTES];
    char title[PROJECT_LINE_MAX];
    uint32_t status = dk_project_status();
    if (dk_project_current(&slot, name) == DK_OK) {
        project_text_title(title, slot, name);
        canvas->text(canvas, MARGIN, PROJECT_Y, title);
        canvas->text(canvas, MARGIN, STATE_Y, project_text_state(status));
        canvas->text(canvas, MARGIN, DATA_Y, project_text_data(status));
    } else {
        canvas->text(canvas, MARGIN, PROJECT_Y, project_text_none());
    }
    const char *exit_text = "[NO] EXIT";
    canvas->text(canvas, (int32_t)canvas->width - MARGIN - canvas->text_width(canvas, exit_text),
                 (int32_t)canvas->height - GLYPH_H - 1, exit_text);
}

void project_screen_init(dk_ui *ui_handle)
{
    ui = ui_handle;
}

void project_screen_open(void *arg)
{
    (void)arg;
    if (!ui)
        return;
    const dk_ui_view_desc desc = {.size = sizeof desc, .id = "project", .draw = draw};
    dk_ui_view_open(ui, &desc);
}
