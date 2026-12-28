/* The machine of test/sample-table. Its DSP object holds a sample track table (src/dsp/machine.s), which is what makes its file claim a sample client. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk/sample/pool.h>

/* Opening its own pool imports `samples`: the module needs the service its file claims a client of. */
static int32_t init(dk_module_ctx *ctx)
{
    dk_sample_pool *own;
    (void)dk_sample_pool_open(ctx, &own);
    return 0;
}

const dk_module_def dk_module = {.init = init};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def),
     .id = "sample_table",
     .label = "SampleTable",
     .short_label = "SMT"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];
