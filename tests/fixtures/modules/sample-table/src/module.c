/* The machine of test/sample-table, declared as the one of test/sine. Its DSP object holds a sample track table (src/dsp/table.s), which is what makes its
   file claim a sample client. */
#include <dk/core/module.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m = dk_machine_add(ctx, DK_MACHINE_ID_SAMPLE_TABLE, "SampleTable", "SMT");
    dk_page *p = dk_machine_add_page(m, "SampleTable", "SMT");
    dk_machine_page_add_param(p, "Level", "LEVEL", 127);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
