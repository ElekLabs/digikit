/* digikit/snapshots: a project has 16 snapshots; a snapshot keeps the knobs the user chose (docs/design/snapshots.md). The DIGIKIT menu row opens the page. */
#include <dk/core/module.h>
#include <dk/platform/menu_row.h>
#include <dk/platform/ui.h>

#include "device_calls.h"
#include "page_view.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_ui *ui = 0;
    int32_t r = dk_ui_open(ctx, &ui);
    if (r != DK_OK)
        return r;
    r = device_calls_init(ctx);
    if (r != DK_OK)
        return r;
    page_view_init(ui, &device_calls);
    return DK_OK;
}

const dk_menu_row_def dk_module_menu_row = {.size = sizeof(dk_menu_row_def),
                                            .open = page_view_open};

const dk_module_def dk_module = {.init = init};
