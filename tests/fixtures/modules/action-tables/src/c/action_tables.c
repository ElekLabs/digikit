/* test/action-tables: a trigger action with an `off`, a value action, and three default bindings (one of a key group, one a CC), as the ColdFire compiler lays them out.
   The proof that patchkit reads the structs of <dk/platform/actions.h> and <dk/platform/bindings.h> at the offsets the compiler gave them. */
#include <dk/core/module.h>
#include <dk/platform/actions.h>
#include <dk/platform/bindings.h>

static uint32_t presses;
static int32_t density;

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

static void set_density(void *arg, uint32_t index, int32_t value)
{
    (void)arg;
    (void)index;
    density = value;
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
     .kind = DK_ACTION_VALUE,
     .min = -3,
     .max = 32,
     .set = set_density},
};
const uint32_t dk_module_actions_count = 2;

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
const uint32_t dk_module_bindings_count = 3;

static int32_t init(dk_module_ctx *ctx)
{
    (void)ctx;
    return density == 0x7fffffff;
}

const dk_module_def dk_module = {.init = init};
