/* digikit/shortcut-manager: the shortcuts of all modules: what each action's keys are, new keys, and the module's keys again. The DIGIKIT menu row opens the page. The keys and
 * the changes belong to the shortcuts service and the runtime's binding list: what the user saved works without this module. The queries of its
 * Workbench page are in shortcut_queries.c. */
#include <dk/core/module.h>
#include <dk/platform/menu_row.h>
#include <dk/platform/ui.h>

#include "shortcuts_view.h"
#include "workbench_descriptor.h"
#include "workbench_queries.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_ui *ui = 0;
    int32_t r = dk_ui_open(ctx, &ui);
    if (r != DK_OK)
        return r;
    /* The descriptor (no settings) is the module's Workbench registration and gives its page an instance; the queries follow it. */
    r = dk_workbench_register(ctx, dk_workbench_descriptor, sizeof dk_workbench_descriptor);
    if (r != DK_OK)
        return r;
    r = dk_workbench_register_queries(ctx, dk_workbench_queries, DK_WORKBENCH_QUERY_COUNT);
    if (r != DK_OK)
        return r;
    shortcuts_view_init(ui, dk_module_ctx_device(ctx));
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
