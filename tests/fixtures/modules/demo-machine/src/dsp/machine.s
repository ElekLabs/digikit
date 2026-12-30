// test/demo-machine: the machine's DSP routines (<dk/machine/machine.h> contract): they do nothing. `render` writes one block of silence (the contract: it writes DK_BLOCK floats) and ends the voice; the symbols follow
// the rule `_<id>_render`, `_<id>_note_on`, `_<id>_desc` of the machine id `demo`.

#include "dk_machine.inc"

.SECTION/PM seg_pmco;
.GLOBAL _demo_render;
.GLOBAL _demo_note_on;

_demo_render:
    I1 = R8;
    R0 = DM(DK_IN_W_OUT, I1);
    I0 = R0;
    R0 = 0;
    LCNTR = DK_BLOCK, DO _demo_zero UNTIL LCE;
_demo_zero: DM(I0, M6) = R0;
    R0 = DK_DONE;
    JUMP (M13, I13);

// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the pack)
_demo_note_on:
    R0 = 0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// dk_machine_desc: magic, contract, n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _demo_desc;
.VAR _demo_desc = DK_MAGIC;
.VAR _demo_desc1 = DK_MACHINE_V1;
.VAR _demo_desc2 = 6;
.VAR _demo_desc3 = DK_MAX_VOICES;
.VAR _demo_desc4 = 8;
.VAR _demo_desc5 = 8;
.VAR _demo_desc6 = 2;
.VAR _demo_desc7 = 0;
