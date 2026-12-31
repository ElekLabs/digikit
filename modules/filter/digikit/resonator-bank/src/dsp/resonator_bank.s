// digikit/resonator-bank: the DSP side of the filter (<dk/filters/gen/filter.h>). This file joins the parts: the smoother of the
// knobs (sdk/dsp/util/smooth.inc), the module's mapping (bands.inc), the level of the bands (sdk/dsp/filter/svf_level.inc), the
// coefficients (rbank_coefs.inc) and the bank (rbank.inc).
//
// What is smoothed: the three knob values, one step each block, before the mapping, so a move is even in pitch and in resonance.
// Not the 40 coefficients: that costs more and can pass through unstable sets. The pole is 2 ms, not the 22 ms of the stock
// knobs, because FREQ arrives with the filter envelope in it, and an envelope must not be slowed.
#include "dk_filter.inc"
#include "dsp/util/recip.inc"
#include "dsp/util/exp2.inc"
#include "dsp/util/tan.inc"
#include "dsp/util/simd.inc"
#include "dsp/util/simd_keep.inc"
#include "dsp/util/smooth.inc"
#include "dsp/filter/svf_coefs.inc"
#include "dsp/filter/svf_level.inc"
#include "dsp/filter/rbank.inc"
#include "dsp/filter/rbank_coefs.inc"
#include "bands.inc"

#define RBNK_PAIRS 4
#define RBNK_POLE 0x3e9122cf             // 1 - exp(-1/3): 2 ms at 1500 blocks a second
// the coefficient block: 0 first-block flag, 1 .. 3 the smoothed knobs, 4 .. 6 the smoother's second words, then the records
#define RBNK_RECORDS_WORD 8
#define RBNK_RECORDS_BYTES 32
#define RBNK_COEF_BYTES (RBNK_RECORDS_BYTES + RBNK_PAIRS * DK_RBANK_PAIR_BYTES)

// The smoothed value of knob word N (target in TGT), written back to the coefficient block at I1; the result in TGT.
// F8 = the pole, F9 = the arrival threshold factor, F12 = the first-block flag.
#define RBNK_SMOOTH(N, TGT) \
    F4 = DM(1 + N, I1); \
    F5 = DM(4 + N, I1); \
    R12 = PASS R12; \
    IF EQ F4 = PASS TGT; \
    DK_SMOOTH_STEP(F4, TGT, F5, F8, F9, F10, F11); \
    DM(1 + N, I1) = F4; \
    DM(4 + N, I1) = F5; \
    TGT = PASS F4

.SECTION/PM seg_pmco;
.GLOBAL _rbnk_coef;
.GLOBAL _rbnk_process;

// R4 = coef, R8 = cutoff (FREQ), R12 = k1 (SPRD), R14 = k2 (Q)
_rbnk_coef:
    DK_KEEP_S_SAVE(_rbnk_saved, I4);
    I1 = R4;
    R0 = R8;
    R1 = R12;
    R2 = R14;
    R12 = DM(0, I1);
    R8 = RBNK_POLE;
    R9 = DK_SMOOTH_NEAR;
    RBNK_SMOOTH(0, F0);
    RBNK_SMOOTH(1, F1);
    RBNK_SMOOTH(2, F2);
    R3 = 1;
    DM(0, I1) = R3;
    I0 = _rbnk_frequencies;
    CALL _rbnk_bands;
    CALL _dk_svf_level;                // ks in F15
    I0 = _rbnk_frequencies;
    MODIFY(I1, RBNK_RECORDS_WORD) (NW);
    R8 = RBNK_PAIRS;
    CALL _dk_rbank_coefs;
    DK_KEEP_S_RESTORE(_rbnk_saved, I4);
    JUMP (M13, I13);

// R4 = coef, R8 = state, R12 = block, R14 = DK_BLOCK
_rbnk_process:
    DK_KEEP_S_SAVE(_rbnk_saved, I4);
    I1 = R4;
    MODIFY(I1, RBNK_RECORDS_WORD) (NW);
    I2 = R8;
    I3 = R12;
    R8 = RBNK_PAIRS;
    CALL _dk_rbank;
    DK_KEEP_S_RESTORE(_rbnk_saved, I4);
    R0 = DK_FILTER_OK;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
.GLOBAL _rbnk_desc;
.VAR _rbnk_desc[7] =
    DK_FILTER_MAGIC, DK_FILTER_V1, 0,     // no clear at a note: the bands ring on, as the stock filters do
    RBNK_COEF_BYTES, RBNK_PAIRS * DK_RBANK_STATE_BYTES,
    1,                                    // one CALL
    0;                                    // no data stack
.VAR _rbnk_saved[16];
.ALIGN 8;
.VAR _rbnk_frequencies[DK_RBNK_BANDS];
