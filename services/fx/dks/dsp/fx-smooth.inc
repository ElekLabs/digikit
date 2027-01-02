// The smoother of the effect knobs and MIX. Its state is this file's alone: for each row, what the module and the blend get in this block.
//
// The knob words of a row, FX_P0_WORD to FX_MIX (p0 to p7, the control word, MIX), arrive together in one transfer (services/fx/src/knobs/row_words.rs). Once a
// block each moves to its target with DK_SMOOTH_STEP. A word takes its target at once when its bit of the mask is set:
//   the row did not run in its last block (was 0: a load, a switch-on, a fault), or the control word is another one than in the last block (a new kit or
//   project, another effect): every word;
//   else: the stepped knobs (bits 0 to 7 of the control word) and the control word itself (bit 8).
// MIX goes from the value of the last block to the value of this one over the samples of the block (the blends of fx-chain.inc and fxsend-b.inc).
//
// State of a row (FXSM words), at the row's byte offset in the table:
//   0 to 9    the values of the row words 4 to 13: 0 to 7 is what the module gets, 8 the control word of the last block, 9 the MIX
//   10 to 19  the arrival threshold of each (DK_SMOOTH_STEP)
//   20        the MIX of the last block
#include "dsp/util/smooth.inc"

#define FXSM_WORDS 10
#define FXSM_CONTROL 8
#define FXSM_MIX 9
#define FXSM_NEAR 10
#define FXSM_MIX_WAS 20

// 4 rows (DK_FX_MAX) of 24 words, as the rows of the table. Initialised data, not bss: the first block compares it before it writes it, and the emulator
// stops the DSP at a branch on a word that nothing wrote.
.SECTION/DM seg_dmda;
.VAR _fxsm[96];
.SECTION/PM seg_pmco;

// In: I4 = the row. Out: I1 = the row's state. Clobbers R0, R1.
_fx_state:
    R0 = I4;
    R1 = _fx_table;
    R0 = R0 - R1;
    R1 = _fxsm;
    R0 = R0 + R1;
    I1 = R0;
    RTS;

// In: I4 = the row, before its module is called. Moves the row's state one block. A row at rest costs the compare only. Clobbers R0-R4, R8-R11, I1-I3.
_fx_smooth:
    CALL _fx_state;
    R0 = DM(FXSM_MIX, I1);
    DM(FXSM_MIX_WAS, I1) = R0;
    R0 = I4;
    R1 = FX_P0_BYTES;
    R0 = R0 + R1;
    I2 = R0;                              // the targets
    R0 = I1;
    I3 = R0;                              // the values
    R2 = 0;
    LCNTR = FXSM_WORDS, DO _fxsm_cmp UNTIL LCE;
        R0 = DM(I2, M6);
        R1 = DM(I3, M6);
        R0 = R0 XOR R1;
_fxsm_cmp: R2 = R2 OR R0;
    R2 = PASS R2;
    IF EQ RTS;                            // every word is at its target
    R0 = DM(FX_WAS, I4);
    R0 = PASS R0;
    IF EQ JUMP _fxsm_all;
    R0 = DM(FX_CONTROL, I4);
    R1 = DM(FXSM_CONTROL, I1);
    COMP(R0, R1);
    IF NE JUMP _fxsm_all;
    R10 = 0xff;
    R10 = R0 AND R10;                     // the stepped knobs
    R10 = BSET R10 BY FXSM_CONTROL;
    JUMP _fxsm_move;
_fxsm_all:
    R10 = 0x3ff;
_fxsm_move:
    R0 = I4;
    R1 = FX_P0_BYTES;
    R0 = R0 + R1;
    I2 = R0;
    R0 = I1;
    I3 = R0;
    R8 = DK_SMOOTH_A;
    R9 = DK_SMOOTH_NEAR;
    R11 = 1;
    LCNTR = FXSM_WORDS, DO _fxsm_l UNTIL LCE;
        R0 = DM(I2, M6);                  // the target
        R2 = DM(0, I3);                   // the value
        R4 = DM(FXSM_NEAR, I3);
        DK_SMOOTH_STEP(F2, F0, F4, F8, F9, F1, F3);
        R3 = R10 AND R11;
        IF NE R2 = PASS R0;               // a masked word takes its target's bits: the control word is no float
        R3 = R10 AND R11;
        IF NE R4 = R4 XOR R4;
        DM(FXSM_NEAR, I3) = R4;
        DM(I3, M6) = R2;
_fxsm_l: R10 = LSHIFT R10 BY -1;
    RTS;
