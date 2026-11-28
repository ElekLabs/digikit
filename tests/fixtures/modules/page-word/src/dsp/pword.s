// test/page-word: a silent machine of the SDK contract that stores page word 0 of its track (`_dk_page_word`, dsp/contract/dk_page_word.inc)
// as its track word (DK_TRACK_WORD_STORE), so the rig and a page read it back. One body for both devices. State per voice: 8 bytes, unused.

#include "dk_machine.inc"
#include "dsp/contract/dk_page_word.inc"
#include "dsp/contract/dk_track_word.inc"

.SECTION/PM seg_pmco;
.GLOBAL _pw_render;
.GLOBAL _pw_note_on;

_pw_render:
    I2 = R8;                              // the voice input
    R0 = DM(DK_IN_W_OUT, I2);
    I0 = R0;
    R0 = 0;
    NOP; NOP; NOP;
    LCNTR = 16, DO _pw_zero UNTIL LCE;
        DM(I0, M6) = R0;
_pw_zero: DM(I0, M6) = R0;
    R2 = DM(DK_IN_W_TRACK, I2);
    R1 = _dk_page_word;
    R1 = LSHIFT R1 BY -2;
    R3 = LSHIFT R2 BY 3;                  // DK_PAGE_WORDS words a track
    R1 = R1 + R3;
    I1 = R1;
    NOP; NOP; NOP;
    R1 = DM(0, I1);                       // page word 0 of the track
    R1 = PASS R1;
    IF EQ JUMP _pw_out;                   // 0: nothing to store
    DK_TRACK_WORD_STORE(I4, R2, R1, R3);
_pw_out:
    R0 = DK_OK;
    JUMP (M13, I13);

// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the manifest and the pack)
_pw_note_on:
    R0 = 0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// dk_machine_desc: magic, contract, n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _pw_desc;
.VAR _pw_desc = DK_MAGIC;
.VAR _pw_desc1 = DK_MACHINE_V1;
.VAR _pw_desc2 = 1;
.VAR _pw_desc3 = DK_MAX_VOICES;
.VAR _pw_desc4 = 8;
.VAR _pw_desc5 = 8;
.VAR _pw_desc6 = 1;
.VAR _pw_desc7 = 0;
