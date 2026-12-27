/* test/menu-row: a row in the DIGIKIT menu (`dk_module_menu_row`, text: the module's name) that opens a full-screen view with a title bar. NO closes it (the default of the view). */
#include <dk/core/module.h>
#include <dk/platform/menu_row.h>
#include <dk/platform/ui.h>
#include <dk/ui/ui.h>

static dk_ui *ui;

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    dk_title_bar_draw(canvas, "MENU ROW", 0);
}

static void open_page(void *arg)
{
    (void)arg;
    const dk_ui_view_desc desc = {.size = sizeof desc, .id = "page", .draw = draw};
    dk_ui_view_open(ui, &desc);
}

const dk_menu_row_def dk_module_menu_row = {.size = sizeof(dk_menu_row_def), .open = open_page};

static int32_t init(dk_module_ctx *ctx)
{
    return dk_ui_open(ctx, &ui);
}

const dk_module_def dk_module = {.init = init};
