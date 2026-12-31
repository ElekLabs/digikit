// Hardware check of the filter seam (docs/findings/252). Not product code.
//
// Each block with knob ON at 50 or more, the effect checks that the three words are stock, writes ours, and puts `_sm_undo` into the fx_send
// slot. In the next block the voices run with our words; then the master function enters `_sm_undo`, which writes the stock words and the slot
// back, before the effect runs again. So nothing of ours stays behind when the effect stops running (knob at 0, unload, fault): the next block
// takes it back by itself. On a firmware whose words differ, the check fails and nothing is written.
#include "dk_fx.inc"
// Slot block words: 12 bytes = word 3, the fx_send slot; 16 = word 4, which no stub reads (the former occupant).
// (The assembler upper-cases macro text, so these addresses are written out.)


.SECTION/PM seg_pmco;
.GLOBAL _sm_process;
.EXTERN _dl_slots;
.EXTERN _fx_sv_m13;
.EXTERN _fx_sv_i12;
.EXTERN _fxs_idle;

_sm_process:                              // R4 = state, R8 = dk_fx_in, R12 = the row's parameter words
    I2 = R8;
    I0 = DM(DK_FX_IN_W_IN, I2);
    I1 = DM(DK_FX_IN_W_OUT, I2);
    LCNTR = DK_FX_BLOCK, DO _sm_copy UNTIL LCE;
        R0 = DM(I0, M6);
_sm_copy: DM(I1, M6) = R0;
    I3 = R12;
    R0 = DM(0, I3);                       // knob ON, a float
    R2 = 0x3f000000;                      // 0.5f
    COMP(F0, F2);
    IF LT JUMP _sm_done;
    R0 = DM(SM_COEF_TAB);
    R2 = SM_COEF_SKIP;
    COMP(R0, R2);
    IF NE JUMP _sm_done;
    R0 = DM(SM_PROC_TAB);
    R2 = SM_PROC_SKIP;
    COMP(R0, R2);
    IF NE JUMP _sm_done;
    R0 = DM(SM_TYPE_WORD);
    R2 = 3;                               // stock: Lowpass 4 is S = 3
    COMP(R0, R2);
    IF NE JUMP _sm_done;
    R0 = DM(_dl_slots + 12);
    R2 = _sm_undo;
    COMP(R0, R2);                         // never keep our own pc as the former one
    IF EQ JUMP _sm_done;
    DM(_dl_slots + 16) = R0;
    R0 = _sm_coef;
    DM(SM_COEF_TAB) = R0;
    R0 = _sm_proc;
    DM(SM_PROC_TAB) = R0;
    R0 = 0;
    DM(SM_TYPE_WORD) = R0;
    DM(_dl_slots + 12) = R2;                     // last
_sm_done:
    R0 = DK_FX_OK;
    JUMP (M13, I13);

// The occupant of fx_send for one block: entered with M13 = 0; R0, M13 and I12 are saved by the stub.
_sm_undo:
    R0 = SM_COEF_SKIP;
    DM(SM_COEF_TAB) = R0;
    R0 = SM_PROC_SKIP;
    DM(SM_PROC_TAB) = R0;
    R0 = 3;
    DM(SM_TYPE_WORD) = R0;
    R0 = DM(_dl_slots + 16);
    DM(_dl_slots + 12) = R0;
    R0 = PASS R0;
    IF EQ JUMP _sm_none;
    I12 = R0;
    JUMP (M13, I12);                      // on to the former occupant, as the stub would
_sm_none:
    M13 = DM(_fx_sv_m13);
    I12 = DM(_fx_sv_i12);
    JUMP _fxs_idle;                       // the stub's empty path

// Coefficient stage of a voice with S = 0: nothing to compute.
_sm_coef:
    JUMP SM_COEF_SKIP;

// Process stage of a voice with S = 0: halve its 32 samples in place.
_sm_proc:
    DM(_sm_save) = R0;
    DM(_sm_save1) = R1;
    DM(_sm_save2) = I4;
    DM(_sm_save3) = L4;
    L4 = 0;
    I4 = SM_BUF;
    R1 = 0x3f000000;                      // 0.5f
    LCNTR = 32, DO _sm_half UNTIL LCE;
        R0 = DM(I4, M5);
        F0 = F0 * F1;
_sm_half: DM(I4, M6) = R0;
    L4 = DM(_sm_save3);
    I4 = DM(_sm_save2);
    R1 = DM(_sm_save1);
    R0 = DM(_sm_save);
    JUMP SM_PROC_SKIP;

.SECTION/DM seg_dmda;
.GLOBAL _sm_desc;
.VAR _sm_desc = DK_FX_MAGIC;
.VAR _sm_desc1 = DK_FX_V1;
.VAR _sm_desc2 = 1;
.VAR _sm_desc3 = 4;
.VAR _sm_desc4 = 0;
.VAR _sm_desc5 = 0;
.VAR _sm_save = 0;
.VAR _sm_save1 = 0;
.VAR _sm_save2 = 0;
.VAR _sm_save3 = 0;
