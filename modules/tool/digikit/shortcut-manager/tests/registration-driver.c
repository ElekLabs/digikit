/* Host driver for the module's init (shortcut_manager.c): the Workbench registration comes first, then the queries, all of them; a refusal of either is the init's and the page on the
 * device is not set up. Aborts on the first failed check. */
#undef NDEBUG
#include <assert.h>

#include "../src/c/shortcut_manager.c"

const dk_workbench_query dk_workbench_queries[DK_WORKBENCH_QUERY_COUNT];

static int32_t registered, queries, refuse_descriptor, refuse_queries;
static uint32_t views;

int32_t dk_ui_open(dk_module_ctx *ctx, dk_ui **ui)
{
    (void)ctx;
    (void)ui;
    return DK_OK;
}

int32_t dk_workbench_register(dk_module_ctx *ctx, const uint8_t *descriptor, uint32_t size)
{
    (void)ctx;
    (void)descriptor;
    (void)size;
    registered++;
    return refuse_descriptor;
}

int32_t dk_workbench_register_queries(dk_module_ctx *ctx, const dk_workbench_query *table,
                                      uint32_t count)
{
    (void)ctx;
    assert(registered == 1 && table == dk_workbench_queries && count == 5);
    queries++;
    return refuse_queries;
}

uint32_t dk_module_ctx_device(dk_module_ctx *ctx)
{
    (void)ctx;
    return 1;
}

void shortcuts_view_init(dk_ui *ui, uint32_t device)
{
    (void)ui;
    (void)device;
    views++;
}

void shortcuts_view_open(void *arg)
{
    (void)arg;
}

static int32_t start(int32_t descriptor, int32_t table)
{
    registered = queries = 0;
    views = 0;
    refuse_descriptor = descriptor;
    refuse_queries = table;
    return dk_module.init(0);
}

int main(void)
{
    assert(start(0, 0) == DK_OK && queries == 1 && views == 1);
    assert(start(DK_E_CONTRACT, 0) == DK_E_CONTRACT && !queries && !views);
    assert(start(0, DK_E_TABLE_FULL) == DK_E_TABLE_FULL && !views);
    return 0;
}
