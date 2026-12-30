// test/machine-minimal: the smallest voice of the SDK contract. `note_on` does nothing and `render` writes one block of zeros and returns DK_DONE: no state and no
// parameter the voice reads.

#include "dk_machine.inc"

.SECTION/PM seg_pmco;
.GLOBAL _mm_render;
.GLOBAL _mm_note_on;

_mm_render:
    I2 = R8;                              // the voice input
    R0 = DM(DK_IN_W_OUT, I2);
    I0 = R0;
    R2 = 0;
    LCNTR = DK_BLOCK, DO _mm_samples UNTIL LCE;
_mm_samples: DM(I0, M6) = R2;
    R0 = DK_DONE;
    JUMP (M13, I13);

// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the manifest and the pack)
_mm_note_on:
    R0 = 0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// dk_machine_desc: magic, contract, n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _mm_desc;
.VAR _mm_desc = DK_MAGIC;
.VAR _mm_desc1 = DK_MACHINE_V1;
.VAR _mm_desc2 = 0;
.VAR _mm_desc3 = DK_MAX_VOICES;
.VAR _mm_desc4 = 8;
.VAR _mm_desc5 = 8;
.VAR _mm_desc6 = 0;
.VAR _mm_desc7 = 0;
