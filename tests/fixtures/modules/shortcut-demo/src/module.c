/* test/shortcut-demo: one action `hint`, hold [TRK] and press [YES] (declared in module.toml, bound with dk_shortcuts_bind). The `shortcuts` service owns the kind. `on` and `off` log one error-level event each
   (an error is kept even when debug is off): "on" with the selected track (dk_selected_track, 0 to 15) as the value, "off" with 0, so a device test observes the calls and
   the track that was selected when the combination completed. */
#include <dk/core/module.h>
#include <dk/core/log.h>
#include <dk/platform/shortcuts.h>

#include "module_ids.h"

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
    dk_shortcuts *shortcuts = 0;
    int32_t r = dk_shortcuts_open(ctx, &shortcuts);
    if (r != DK_OK)
        return r;
    return dk_shortcuts_bind(shortcuts, &DK_SHORTCUT_HINT, on, off, 0);
}

const dk_module_def dk_module = {.init = init};
