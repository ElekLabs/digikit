// test/glyph-set: the effect f0's DSP routine (<dk/fx/fx.h> contract): it passes the block through. Symbols _f0_process and _f0_desc.

#include "dk_fx.inc"

.SECTION/PM seg_pmco;
.GLOBAL _f0_process;

_f0_process:                           // R4 = state, R8 = dk_fx_in, R12 = the row's parameter words
    R0 = DK_FX_OK;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// dk_fx_desc: magic, contract, n_params, state_bytes, max_call_depth, stack_bytes.
.GLOBAL _f0_desc;
.VAR _f0_desc = DK_FX_MAGIC;
.VAR _f0_desc1 = DK_FX_V1;
.VAR _f0_desc2 = 7;
.VAR _f0_desc3 = 4;
.VAR _f0_desc4 = 0;
.VAR _f0_desc5 = 0;
