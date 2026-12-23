/* digikit/mantra: per track, a generator decides which steps of a programmed track play in each pass. `init` registers the Workbench side (the descriptor and the queries of workbench/mantra.proto), starts the policy of
 * mantra.c (it opens the settings and sequencer services and hears the passes of the owned tracks) and opens the UI service; the action `mantra` (open the device page) is the const tables below. The generators are pure
 * functions (generators/). Unloading the module releases its tracks: every programmed trig plays again. */

#include <dk/core/module.h>
#include <dk/platform/actions.h>
#include <dk/platform/bindings.h>
#include <dk/platform/ui.h>

#include "mantra.h"
#include "mantra_page.h"
#include "workbench_descriptor.h"
#include "workbench_queries.h"

/* The settings can change at any time (the Workbench page, the device, a project), so the module follows them in its own `tick`, which the runtime calls in each UI pass as this module. A `dk_ui_tick`
 * timer would not do: its callback runs as the UI module, and the sequencer service refuses a claim from it (DK_E_CONTEXT). */
static void tick(dk_module_ctx *ctx)
{
    (void)ctx;
    mantra_sync();
}

/* The Workbench page: the descriptor (it holds no settings) gives the page its instance of this module, and the queries answer it. */
static int32_t register_workbench_page(dk_module_ctx *ctx)
{
    int32_t r = dk_workbench_register(ctx, dk_workbench_descriptor, sizeof dk_workbench_descriptor);
    if (r != DK_OK)
        return r;
    return dk_workbench_register_queries(ctx, dk_workbench_queries, DK_WORKBENCH_QUERY_COUNT);
}

/* The page on the device's screen, which the action `mantra` opens. */
static int32_t prepare_device_page(dk_module_ctx *ctx)
{
    dk_ui *ui = 0;
    int32_t r = dk_ui_open(ctx, &ui);
    if (r != DK_OK)
        return r;
    mantra_page_init(ui);
    return DK_OK;
}

static int32_t init(dk_module_ctx *ctx)
{
    int32_t r = prepare_device_page(ctx);
    if (r != DK_OK)
        return r;
    r = register_workbench_page(ctx);
    if (r != DK_OK)
        return r;
    return mantra_start(ctx);
}

/* [TRK]+[PAGE] opens the Mantra page. */
const dk_action_def dk_module_actions[] = {
    {.size = sizeof(dk_action_def),
     .id = "mantra",
     .label = "Mantra page",
     .kind = DK_ACTION_TRIGGER,
     .on = mantra_page_open},
};
const uint32_t dk_module_actions_count = sizeof dk_module_actions / sizeof dk_module_actions[0];

const dk_binding_def dk_module_bindings[] = {
    {.size = sizeof(dk_binding_def),
     .target = "mantra",
     .source = DK_SOURCE_KEY,
     .code.key = {.hold = DK_KEY_TRK, .press = DK_KEY_PAGE}},
};
const uint32_t dk_module_bindings_count = sizeof dk_module_bindings / sizeof dk_module_bindings[0];

const dk_module_def dk_module = {.init = init, .tick = tick};
