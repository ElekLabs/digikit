/* digikit/snapshots: a project has 16 snapshots; a snapshot keeps the knobs the user chose (docs/design/snapshots.md). The DIGIKIT menu row opens the page; YES +
   TRIG n sets snapshot n or puts it off. */
#include <dk/core/module.h>
#include <dk/input/gen/imports.h>
#include <dk/platform/actions.h>
#include <dk/platform/bindings.h>
#include <dk/platform/menu_row.h>
#include <dk/platform/ui.h>
#include <dk/shared/keys.h>

#include "device/device_calls.h"
#include "edit/edit_view.h"
#include "keys/slot_key_view.h"
#include "line/header_view.h"
#include "morph/morph_view.h"
#include "page/page_view.h"
#include "store/snapshot_store.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_ui *ui = 0;
    int32_t r = dk_ui_open(ctx, &ui);
    if (r != DK_OK)
        return r;
    r = device_calls_init(ctx);
    if (r != DK_OK)
        return r;
    /* without core/input the page works; EDIT then leaves the menus for the user to close */
    dk_input *input = 0;
    if (dk_input_open(ctx, &input) != DK_OK)
        input = 0;
    header_view_init(ui);
    edit_view_init(&device_calls);
    page_view_init(ui, input, dk_module_ctx_device(ctx), &device_calls);
    slot_key_view_init(ui, page_view_show);
    morph_view_init(ui, &device_calls);
    return DK_OK;
}

/* The runtime closes the module's views, and the shortcuts service ends its key mode. What EDIT changed stays in the project, and the page offers to put it back. */
static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    morph_view_fini();
    edit_view_fini();
    slot_key_view_fini();
    header_view_fini();
}

static void on_slot(void *arg, uint32_t index)
{
    (void)arg;
    slot_key_view((uint8_t)(index + 1u));
}

const dk_action_def dk_module_actions[] = {
    {.size = sizeof(dk_action_def),
     .id = "snapshot",
     .label = "SNAPSHOT",
     .kind = DK_ACTION_TRIGGER,
     .count = SNAPSHOTS,
     .on = on_slot},
};
const uint32_t dk_module_actions_count = sizeof dk_module_actions / sizeof dk_module_actions[0];

const dk_binding_def dk_module_bindings[] = {
    {.size = sizeof(dk_binding_def),
     .target = "snapshot",
     .source = DK_SOURCE_KEY,
     .code.key = {.hold = DK_KEY_YES, .press = DK_KEYGROUP_TRIG}},
};
const uint32_t dk_module_bindings_count = sizeof dk_module_bindings / sizeof dk_module_bindings[0];

const dk_menu_row_def dk_module_menu_row = {.size = sizeof(dk_menu_row_def),
                                            .open = page_view_open};

const dk_module_def dk_module = {.init = init, .fini = fini};
