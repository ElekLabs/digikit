/* digikit/shortcut-manager: the shortcuts of all modules: what each action's keys are, new keys, and the module's keys again. The DIGIKIT menu row opens the page. The keys and
 * the changes belong to the shortcuts service and the runtime's binding list: what the user saved works without this module. */
#include <dk/core/module.h>
#include <dk/platform/menu_row.h>
#include <dk/platform/ui.h>

#include "shortcuts_view.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_ui *ui = 0;
    const int32_t r = dk_ui_open(ctx, &ui);
    if (r != DK_OK)
        return r;
    shortcuts_view_init(ui);
    return DK_OK;
}

const dk_menu_row_def dk_module_menu_row = {.size = sizeof(dk_menu_row_def),
                                            .open = shortcuts_view_open};

/* The runtime closes the module's views when it unloads; the service ends a recording whose page is gone. */
static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
}

const dk_module_def dk_module = {.init = init, .fini = fini};
