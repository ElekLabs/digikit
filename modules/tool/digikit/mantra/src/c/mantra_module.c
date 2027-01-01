/* digikit/mantra: the module's entry points and its action. */

#include <dk/core/module.h>
#include <dk/platform/actions.h>
#include <dk/platform/bindings.h>
#include <dk/platform/ui.h>

#include "generator/script_store.h"
#include "mantra.h"
#include "page/mantra_page.h"
#include "workbench_descriptor.h"
#include "workbench_queries.h"

/* Not a `dk_ui_tick` timer: it runs as the UI module, and the sequencer refuses its claim. */
static void tick(dk_module_ctx *ctx)
{
    (void)ctx;
    mantra_tick();
}

static int32_t register_workbench_page(dk_module_ctx *ctx)
{
    int32_t r = dk_workbench_register(ctx, dk_workbench_descriptor, sizeof dk_workbench_descriptor);
    if (r != DK_OK)
        return r;
    return dk_workbench_register_queries(ctx, dk_workbench_queries, DK_WORKBENCH_QUERY_COUNT);
}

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

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    script_store_clear();
}

/* [TRK]+[PAGE] */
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

const dk_module_def dk_module = {.init = init, .fini = fini, .tick = tick};
