/* The machine of test/sample-table. Its DSP object holds a sample track table (src/dsp/machine.s), which is what makes its file claim a sample client. */
#include <dk/core/module.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine_add(ctx, DK_MACHINE_ID_SAMPLE_TABLE, "SampleTable", "SMT");
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
