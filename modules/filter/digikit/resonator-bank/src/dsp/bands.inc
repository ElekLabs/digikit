// The musical mapping of Resonator Bank: the three knobs to eight frequencies and one resonance.
//
//   FREQ  the middle of the bank: 20 Hz at 0, 5 kHz at 1, the same ratio for the same turn      f = 20 x 250^FREQ
//   SPRD  the step from a band to the next: 0 octaves at 0, 2 octaves at 1                      s = 2 SPRD
//   Q     the resonance of every band: 0.7 at 0, 50 at 1, the same ratio for the same turn      Q = 0.7 (50 / 0.7)^Q
//
// The DK_RBNK_BANDS bands lie around the middle, (bands - 1) / 2 steps below it to as many above. A band that would leave
// 20 Hz .. 0.45 fs waits at the limit, so it does not click in or out.
//
// _rbnk_bands (CALL, returns with RTS):
//   in:    F0 = FREQ, F1 = SPRD, F2 = Q, each 0.0 to 1.0 (the caller limits them);
//          I0 = where the DK_RBNK_BANDS frequencies over fs go, the lowest first.
//   out:   F13 = the ratio of two neighbouring bands, 2^s; F14 = k = 1 / Q.
//   Clobbers F0 .. F12, I0, ASTAT, the loop registers. SIMD off.
// Needs "dsp/util/exp2.inc" included before this file.

// The number of bands, even, and half of it: the bank takes two bands at a time.
#define DK_RBNK_BANDS 8
#define DK_RBNK_PAIRS 4
#if DK_RBNK_BANDS - 2 * DK_RBNK_PAIRS
#error "DK_RBNK_PAIRS is not half of DK_RBNK_BANDS"
#endif

.SECTION/PM seg_pmco;
_rbnk_bands:
    // the lowest band over fs = 2^(log2(20 / 48000) + log2(250) FREQ - (bands - 1) SPRD)
    R4 = 0x40fee7b4;                   // log2(250)
    R5 = 0xc133a93e;                   // log2(20 / 48000)
    R6 = DK_RBNK_BANDS - 1;
    F6 = FLOAT R6;
    F3 = F0 * F4;
    F6 = F1 * F6;
    F3 = F3 - F6;
    F3 = F3 + F5;
    DK_EXP2(F12, F3, R8, F9, R10, F10);
    F3 = F1 + F1;
    DK_EXP2(F13, F3, R8, F9, R10, F10);     // 2^s
    R4 = 0xc0c511da;                   // -log2(50 / 0.7)
    R5 = 0x3f03bb11;                   // -log2(0.7)
    F3 = F2 * F4;
    F3 = F3 + F5;
    DK_EXP2(F14, F3, R8, F9, R10, F10);     // 1 / Q
    R10 = 0x3ee66666;                  // 0.45
    R11 = 0x39da740e;                  // 20 / 48000
    LCNTR = DK_RBNK_BANDS, DO _rbnk_bands_end UNTIL LCE;
        F0 = MAX(F12, F11);
        F0 = MIN(F0, F10);
        F12 = F12 * F13;
_rbnk_bands_end: DM(I0, M6) = F0;
    RTS;
