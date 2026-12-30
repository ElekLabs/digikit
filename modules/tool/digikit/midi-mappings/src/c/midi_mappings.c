/* digikit/midi-mappings: the MIDI mappings of the device, and LEARN. The DIGIKIT menu row opens the list. The mappings and LEARN belong to the midi service: what the
 * user mapped works without this module. The queries of its Workbench page are in mapping_queries.c. */
#include <dk/core/module.h>
#include <dk/platform/menu_row.h>
#include <dk/platform/midi.h>
#include <dk/platform/ui.h>

#include "learn_view.h"
#include "mappings_view.h"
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
    /* without core/input the page works; LEARN then leaves the menus for the user to close */
    dk_input *input = 0;
    if (dk_input_open(ctx, &input) != DK_OK)
        input = 0;
    const uint32_t device = dk_module_ctx_device(ctx);
    learn_view_init(ui, device);
    mappings_view_init(ui, input, device);
    return DK_OK;
}

const dk_menu_row_def dk_module_menu_row = {.size = sizeof(dk_menu_row_def),
                                            .open = mappings_view_open};

/* The runtime closes the module's views when it unloads; LEARN ends with the screen that shows it. */
static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    learn_view_stop();
}

const dk_module_def dk_module = {.init = init, .fini = fini};
