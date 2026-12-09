// test/glyph-set: the machine g3's DSP routines (<dk/machine/machine.h> contract): they do nothing. Symbols _g3_render, _g3_note_on and _g3_desc.

#include "dk_machine.inc"

.SECTION/PM seg_pmco;
.GLOBAL _g3_render;
.GLOBAL _g3_note_on;

_g3_render:
    R0 = DK_DONE;
    JUMP (M13, I13);

// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the pack)
_g3_note_on:
    R0 = 0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// dk_machine_desc: magic, contract, n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _g3_desc;
.VAR _g3_desc = DK_MAGIC;
.VAR _g3_desc1 = DK_MACHINE_V1;
.VAR _g3_desc2 = 6;
.VAR _g3_desc3 = DK_MAX_VOICES;
.VAR _g3_desc4 = 8;
.VAR _g3_desc5 = 8;
.VAR _g3_desc6 = 2;
.VAR _g3_desc7 = 0;
