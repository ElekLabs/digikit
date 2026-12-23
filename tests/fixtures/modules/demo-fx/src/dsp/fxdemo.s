// test/demo-fx: the effect's DSP routine (<dk/fx/fx.h> contract): it passes the block through, out = in. The knobs are the page's; the routine reads none of them.
// The symbols follow the rule `_<dsp>_process`, `_<dsp>_desc` of the `dsp = "fd"` of module.toml.

#include "dk_fx.inc"

.SECTION/PM seg_pmco;
.GLOBAL _fd_process;

_fd_process:                              // R4 = state, R8 = dk_fx_in, R12 = the row's parameter words
    I2 = R8;                              // the dk_fx_in
    I0 = DM(DK_FX_IN_W_IN, I2);
    I1 = DM(DK_FX_IN_W_OUT, I2);
    LCNTR = DK_FX_BLOCK, DO _fd_loop UNTIL LCE;
        R0 = DM(I0, M6);
_fd_loop: DM(I1, M6) = R0;
    R0 = DK_FX_OK;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// dk_fx_desc: magic, contract, n_params, state_bytes, max_call_depth, stack_bytes.
.GLOBAL _fd_desc;
.VAR _fd_desc = DK_FX_MAGIC;
.VAR _fd_desc1 = DK_FX_V1;
.VAR _fd_desc2 = 3;
.VAR _fd_desc3 = 4;
.VAR _fd_desc4 = 0;
.VAR _fd_desc5 = 0;
