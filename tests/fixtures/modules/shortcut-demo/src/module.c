/* test/shortcut-demo: one action `hint`, hold [TRK] and press [YES] (const tables below; the `shortcuts` service binds them when the module loads). `on` and `off` log one error-level event each
   (an error is kept even when debug is off): "on" with the selected track (dk_selected_track, 0 to 15) as the value, "off" with 0, so a device test observes the calls and
   the track that was selected when the combination completed. */
#include <dk/core/module.h>
#include <dk/core/log.h>
#include <dk/platform/actions.h>
#include <dk/platform/key_bindings.h>

static void on(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    dk_log(0, "on", (uint32_t)dk_selected_track());
}

static void off(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    dk_log(0, "off", 0);
}

static int32_t init(dk_module_ctx *ctx)
{
    (void)ctx;
    return DK_OK;
}

const dk_action_def dk_module_actions[] = {
    {.size = sizeof(dk_action_def),
     .id = "hint",
     .label = "TRACK NAME HINT",
     .kind = DK_ACTION_TRIGGER,
     .on = on,
     .off = off},
};
const uint32_t dk_module_actions_count = 1;

const dk_key_binding_def dk_module_key_bindings[] = {
    {.size = sizeof(dk_key_binding_def), .action = "hint", .hold = DK_KEY_TRK, .press = DK_KEY_YES},
};
const uint32_t dk_module_key_bindings_count = 1;

const dk_module_def dk_module = {.init = init};
