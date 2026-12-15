/* digikit/mantra: per track, a generator decides which steps of a programmed track play in each pass. `init` opens the sequencer, settings and UI services, registers the
 * settings of workbench.toml and hears the passes of the owned tracks (`dk_sequencer_on_pass`); the action `mantra` (open the device page) is the const tables below. The policy is in mantra.c; the
 * generators are pure functions (generators/). Unloading the module releases its tracks: every programmed trig plays again. */

#include <dk/core/module.h>
#include <dk/platform/settings.h>
#include <dk/platform/actions.h>
#include <dk/platform/key_bindings.h>
#include <dk/platform/ui.h>

#include "lanes.h"
#include "mantra.h"
#include "mantra_page.h"
#include "workbench_descriptor.h"

/* The lanes' settings can change at any time (the Workbench, a project), so the module follows them in its own `tick`, which the runtime calls in each UI pass as this module. A `dk_ui_tick`
 * timer would not do: its callback runs as the UI module, and the sequencer service refuses a claim from it (DK_E_CONTEXT). */
static void tick(dk_module_ctx *ctx)
{
    (void)ctx;
    mantra_sync();
}

static int32_t init(dk_module_ctx *ctx)
{
    dk_ui *ui = 0;
    dk_settings *settings = 0;
    dk_sequencer *sequencer = 0;
    int32_t r = dk_ui_open(ctx, &ui);
    if (r == DK_OK)
        r = dk_settings_open(ctx, &settings);
    if (r == DK_OK)
        r = dk_workbench_register(ctx, dk_workbench_descriptor, sizeof dk_workbench_descriptor);
    if (r == DK_OK)
        r = dk_sequencer_open(ctx, &sequencer);
    if (r != DK_OK)
        return r;
    lanes_init(settings);
    mantra_init(sequencer, (uint32_t)dk_device_track_count());
    mantra_page_init(ui);
    return dk_sequencer_on_pass(sequencer, mantra_on_pass, 0);
}

/* [TRK]+[PAGE] opens the Mantra page. */
const dk_action_def dk_module_actions[] = {
    {.size = sizeof(dk_action_def),
     .id = "mantra",
     .label = "Mantra page",
     .kind = DK_ACTION_TRIGGER,
     .on = mantra_page_open},
};
const uint32_t dk_module_actions_count = 1;

const dk_key_binding_def dk_module_key_bindings[] = {
    {.size = sizeof(dk_key_binding_def),
     .action = "mantra",
     .hold = DK_KEY_TRK,
     .press = DK_KEY_PAGE},
};
const uint32_t dk_module_key_bindings_count = 1;

const dk_module_def dk_module = {.init = init, .tick = tick};
