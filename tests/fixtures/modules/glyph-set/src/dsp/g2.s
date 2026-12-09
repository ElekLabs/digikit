// test/glyph-set: the machine g2's DSP routines (<dk/machine/machine.h> contract): they do nothing. Symbols _g2_render, _g2_note_on and _g2_desc.

#include "dk_machine.inc"

.SECTION/PM seg_pmco;
.GLOBAL _g2_render;
.GLOBAL _g2_note_on;

_g2_render:
    R0 = DK_DONE;
    JUMP (M13, I13);

// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the pack)
_g2_note_on:
    R0 = 0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// dk_machine_desc: magic, contract, n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _g2_desc;
.VAR _g2_desc = DK_MAGIC;
.VAR _g2_desc1 = DK_MACHINE_V1;
.VAR _g2_desc2 = 6;
.VAR _g2_desc3 = DK_MAX_VOICES;
.VAR _g2_desc4 = 8;
.VAR _g2_desc5 = 8;
.VAR _g2_desc6 = 2;
.VAR _g2_desc7 = 0;
