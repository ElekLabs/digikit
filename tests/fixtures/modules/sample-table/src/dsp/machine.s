// test/sample-table: a machine that does nothing (`render` ends the voice at once) beside a sample track table (<dk/sample/pool.h>) that no voice reads:
// 16 records of 8 words and 16 control sets of 4 words.

#include "dk_machine.inc"

.SECTION/PM seg_pmco;
.GLOBAL _st_render;
.GLOBAL _st_note_on;

_st_render:
    R0 = DK_DONE;
    JUMP (M13, I13);

// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the pack)
_st_note_on:
    R0 = 0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
.PKDATA _st_sample_rec, 512;
.PKDATA _st_sample_ctl, 256;
// dk_machine_desc: magic, contract, n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _st_desc;
.VAR _st_desc = DK_MAGIC;
.VAR _st_desc1 = DK_MACHINE_V1;
.VAR _st_desc2 = 0;
.VAR _st_desc3 = DK_MAX_VOICES;
.VAR _st_desc4 = 8;
.VAR _st_desc5 = 8;
.VAR _st_desc6 = 2;
.VAR _st_desc7 = 0;
