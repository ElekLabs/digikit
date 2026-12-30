/* digikit/project-manager: a read-only screen of the current project, opened from the DIGIKIT menu (`dk_module_menu_row`). The calls
 * dk_project_current and dk_project_status make the project service a hard need of the module. */

#include <dk/core/module.h>
#include <dk/platform/menu_row.h>
#include <dk/platform/ui.h>

#include "project_view.h"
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
    project_view_init(ui);
    return DK_OK;
}

const dk_menu_row_def dk_module_menu_row = {.size = sizeof(dk_menu_row_def),
                                            .open = project_view_open};

/* The runtime closes the module's views when it unloads. */
static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
}

const dk_module_def dk_module = {.init = init, .fini = fini};
