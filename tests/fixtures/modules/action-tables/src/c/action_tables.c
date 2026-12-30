/* test/action-tables: two trigger actions, one with an `off`, three default bindings (one of a key group, one a CC) and a DIGIKIT menu row, as the ColdFire compiler lays them out.
   The proof that patchkit reads the structs of <dk/platform/actions.h> and <dk/platform/bindings.h> at the offsets the compiler gave them. */
#include <dk/core/module.h>
#include <dk/platform/actions.h>
#include <dk/platform/bindings.h>
#include <dk/platform/menu_row.h>

static uint32_t presses;
static uint32_t density;

static void open_page(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    presses++;
}

static void close_page(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
}

static void bump_density(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    density++;
}

const dk_action_def dk_module_actions[] = {
    {.size = sizeof(dk_action_def),
     .id = "page",
     .label = "Test page",
     .kind = DK_ACTION_TRIGGER,
     .on = open_page,
     .off = close_page,
     .arg = &presses},
    {.size = sizeof(dk_action_def),
     .id = "density",
     .label = "Density",
     .kind = DK_ACTION_TRIGGER,
     .on = bump_density},
};
const uint32_t dk_module_actions_count = sizeof dk_module_actions / sizeof dk_module_actions[0];

const dk_binding_def dk_module_bindings[] = {
    {.size = sizeof(dk_binding_def),
     .target = "page",
     .source = DK_SOURCE_KEY,
     .code.key = {.hold = DK_KEY_TRK, .press = DK_KEY_PAGE}},
    {.size = sizeof(dk_binding_def),
     .target = "page",
     .source = DK_SOURCE_KEY,
     .code.key = {.hold = DK_KEY_FUNC, .press = DK_KEYGROUP_TRACK}},
    {.size = sizeof(dk_binding_def),
     .target = "density",
     .source = DK_SOURCE_CC,
     .code.midi = {.number = 20}},
};
const uint32_t dk_module_bindings_count = sizeof dk_module_bindings / sizeof dk_module_bindings[0];

static void open_row(void *arg)
{
    (void)arg;
    presses++;
}

const dk_menu_row_def dk_module_menu_row = {.size = sizeof(dk_menu_row_def), .open = open_row};

static int32_t init(dk_module_ctx *ctx)
{
    (void)ctx;
    return density == 0x7fffffff;
}

const dk_module_def dk_module = {.init = init};
