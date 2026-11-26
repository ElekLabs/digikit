// test/track-word: a silent machine of the SDK contract that stores its block number + 1 as the track word of its track
// (DK_TRACK_WORD_STORE, dsp/contract/dk_track_word.inc), one body for both devices. State per voice: 8 bytes, unused.

#include "dk_machine.inc"
#include "dsp/contract/dk_track_word.inc"

.SECTION/PM seg_pmco;
.GLOBAL _tw_render;
.GLOBAL _tw_note_on;

_tw_render:
    I2 = R8;                              // the voice input
    R0 = DM(DK_IN_W_OUT, I2);
    I0 = R0;
    R0 = 0;
    NOP; NOP; NOP;
    LCNTR = 16, DO _tw_zero UNTIL LCE;
        DM(I0, M6) = R0;
_tw_zero: DM(I0, M6) = R0;
    R1 = DM(DK_IN_W_BLOCK, I2);
    R1 = R1 + 1;                          // 0 means "no value"
    R2 = DM(DK_IN_W_TRACK, I2);
    DK_TRACK_WORD_STORE(I4, R2, R1, R3);
    R0 = DK_OK;
    JUMP (M13, I13);

// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the manifest and the pack)
_tw_note_on:
    R0 = 0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// dk_machine_desc: magic, contract, n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _tw_desc;
.VAR _tw_desc = DK_MAGIC;
.VAR _tw_desc1 = DK_MACHINE_V1;
.VAR _tw_desc2 = 1;
.VAR _tw_desc3 = DK_MAX_VOICES;
.VAR _tw_desc4 = 8;
.VAR _tw_desc5 = 8;
.VAR _tw_desc6 = 1;
.VAR _tw_desc7 = 0;
