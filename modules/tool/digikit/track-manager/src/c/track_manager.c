/* digikit/track-manager: names for the tracks. `init` loads the names, the DIGIKIT menu row opens the manager; the action "hint" ([TRK]+[YES]) is the const tables below that shows
 * the name of the active track while it is held. The names are saved in the module's settings under the key "names". */

#include <dk/core/module.h>
#include <dk/platform/settings.h>
#include <dk/platform/actions.h>
#include <dk/platform/bindings.h>
#include <dk/platform/menu_row.h>
#include <dk/platform/ui.h>

#include "hint_view.h"
#include "manager_view.h"
#include "track_names.h"

static track_names names;
static dk_settings *settings;

static int32_t init(dk_module_ctx *ctx)
{
    track_names_init(&names, dk_device_track_count());
    if (dk_settings_open(ctx, &settings) == DK_OK) {
        uint8_t value[TRACK_NAMES_ENCODED_MAX];
        int32_t len = dk_settings_get(settings, TRACK_NAMES_KEY, value, sizeof value);
        if (len >= 0)
            track_names_load(&names, value, (uint32_t)len);
    } else {
        settings = 0;
    }
    dk_ui *ui = 0;
    int32_t r = dk_ui_open(ctx, &ui);
    if (r != DK_OK)
        return r;
    manager_view_init(ui, &names, settings);
    hint_view_init(ui, &names);
    return DK_OK;
}

const dk_menu_row_def dk_module_menu_row = {.size = sizeof(dk_menu_row_def),
                                            .open = manager_view_open};

/* [TRK]+[YES] shows the name of the active track while it is held (the shortcuts service binds the tables when the module loads). */
const dk_action_def dk_module_actions[] = {
    {.size = sizeof(dk_action_def),
     .id = "hint",
     .label = "Track name hint",
     .kind = DK_ACTION_TRIGGER,
     .on = hint_view_show,
     .off = hint_view_hide},
};
const uint32_t dk_module_actions_count = sizeof dk_module_actions / sizeof dk_module_actions[0];

const dk_binding_def dk_module_bindings[] = {
    {.size = sizeof(dk_binding_def),
     .target = "hint",
     .source = DK_SOURCE_KEY,
     .code.key = {.hold = DK_KEY_TRK, .press = DK_KEY_YES}},
};
const uint32_t dk_module_bindings_count = sizeof dk_module_bindings / sizeof dk_module_bindings[0];

/* The runtime closes the module's views when it unloads. */
static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
}

const dk_module_def dk_module = {.init = init, .fini = fini};
