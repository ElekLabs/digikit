// digikit DSP kernels: the coefficients of a bank (filter/rbank.inc) from the frequency of each band and one resonance.
//
// _dk_rbank_coefs (private entry: CALL, returns with RTS):
//   in:    I0 = the frequencies over fs, one float for each band, each above 0 and at most 0.45, 8-byte aligned;
//          I1 = the records to write; F14 = k = 1 / Q; F15 = ks, k times the level of a band (filter/svf_coefs.inc);
//          R8 = the number of pairs.
//   maths: g = tan(pi f / fs) (util/tan.inc), then filter/svf_coefs.inc.
// Two bands at a time under SIMD: off on entry and on return; the caller keeps the S registers.
// Clobbers F0 .. F9, R14, R15, their S registers, I0, I1, ASTAT, the loop registers.
// Needs "dsp/util/recip.inc", "dsp/util/tan.inc", "dsp/util/simd.inc", "dsp/filter/svf_coefs.inc" and
// "dsp/filter/rbank.inc" included before this file.

.SECTION/PM seg_pmco;
_dk_rbank_coefs:
    S14 = R14;
    S15 = R15;
    DK_SIMD_ON;
    NOP;
    LCNTR = R8, DO _dk_rbank_coefs_end UNTIL LCE;
        F1 = DM(0, I0);                // the frequencies of the pair
        MODIFY(I0, 2) (NW);
        DK_TAN(F2, F1, F3, F4, F5, R6, F6);
        DK_SVF_COEFS(F7, F8, F9, F0, F1, F2, F14, F15, F3, F4, R6, F6);
        DK_RBANK_STORE_PAIR(I1, F7, F8, F9, F0, F1);
_dk_rbank_coefs_end: NOP;
    DK_SIMD_OFF;
    RTS;
