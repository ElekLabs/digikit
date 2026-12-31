// digikit DSP kernels: a bank of bandpass bands (TPT state-variable filters) summed, two bands in one instruction: PEx takes
// the even band of a pair, PEy the odd one. The bank knows its coefficients and its state only: what frequencies and what
// resonance they stand for is the caller's (filter/rbank_coefs.inc makes them from frequencies).
//
// _dk_rbank (private entry: CALL, returns with RTS): one channel, DK_BLOCK samples, in place.
//   in:    I1 = the coefficients, one record of DK_RBANK_PAIR_BYTES for each pair, 8-byte aligned;
//          I2 = the state, DK_RBANK_STATE_BYTES for each pair, 8-byte aligned, zeroed for a new source;
//          I3 = the block (read and written with SIMD off, so it can be in any data memory);
//          R8 = the number of pairs, 1 or more;
//          F9 = the level of the input, the same for every band.
//   out:   block = the sum of the bands' outputs. A band with the coefficients of svf_coefs.inc has gain F9 ks / k at its
//          centre.
//   The level scales the input, before the state, so what rings in a band keeps its size when the level or the resonance
//   changes. A level on the output would make a ringing band as loud as the new level at once.
//   State far below 1e-18 is set to zero, so a silent input ends in silence (or, at low frequencies, stays below -240 dB)
//   and no value comes near the denormal range.
//
// A coefficient record, 32-bit words: [even, odd] for each of ka1, e1, a2d, ka2, a3d (DK_RBANK_STORE_PAIR writes one). A state
// record: ic1 even, ic1 odd, ic2 even, ic2 odd.
//
// Scratch is static (not re-entrant). SIMD is on inside, off on return (dsp/util/simd.inc); the caller keeps S0 .. S15.
// Clobbers F0 .. F15, S0 .. S15, I0 .. I5, M1 .. M3, ASTAT, the loop registers. M5 = 0, M6 = 1, L0 .. L5 = 0.
// Needs DK_BLOCK and "dsp/util/simd.inc" included before this file.

#define DK_RBANK_PAIR_BYTES 40
#define DK_RBANK_STATE_BYTES 16

// Write the record of a pair at PTR (an I register on it) and step to the next. SIMD on: each register gives [even, odd].
#define DK_RBANK_STORE_PAIR(PTR, KA1, E1, A2D, KA2, A3D) \
    DM(0, PTR) = KA1; \
    DM(2, PTR) = E1; \
    DM(4, PTR) = A2D; \
    DM(6, PTR) = KA2; \
    DM(8, PTR) = A3D; \
    MODIFY(PTR, 10) (NW)

// The band loop of a pair, the schedule of _dk_svf_band (filter/svf.inc) with a step of two words: 6 instructions per sample
// for both bands. I4 = the doubled input, I5 and I0 = the doubled sum (read and written), M2 = 2.
#define DK_RBANK_PAIR_SLOTS_0_TO_5 \
    F9 = F2 * F4, F3 = F11 - F12; \
    F10 = F0 * F4, F11 = F10 + F15, F13 = DM(I5, M2); \
    F13 = F3 * F6, F11 = F11 + F13; \
    F14 = F3 * F7, F4 = F8 + F13, DM(I0, M2) = F11; \
    F15 = F3 * F5, F11 = F9 + F14

// A state value with 1e-18 (in F3) added and taken off again: what is far below it becomes 0. Both elements, no condition.
#define DK_RBANK_FLUSH(REG) \
    REG = REG + F3; \
    REG = REG - F3

.SECTION/PM seg_pmco;
_dk_rbank:
    // the scratch, on an 8-byte boundary
    R0 = _dk_rbank_scratch;
    R1 = 7;
    R0 = R0 + R1;
    R1 = -8;
    R0 = R0 AND R1;
    I0 = R0;
    R1 = 256;
    R2 = R0 + R1;
    I5 = R2;
    I4 = I3;
    R1 = 0;
    LCNTR = DK_BLOCK, DO _dk_rbank_double_end UNTIL LCE;
        R3 = DM(I4, M6);
        F3 = F3 * F9, DM(I5, M6) = R1;
        DM(I0, M6) = R3;
        DM(I0, M6) = R3;
_dk_rbank_double_end: DM(I5, M6) = R1;
    M1 = R0;                           // the doubled input and the sums: the band loop uses every data register
    M3 = R2;
    M2 = 2;
    DK_SIMD_ON;
    NOP;
    LCNTR = R8, DO _dk_rbank_pairs_end UNTIL LCE;
        I4 = M1;
        I0 = M3;
        I5 = M3;
        F0 = DM(0, I1);                // ka1
        F1 = DM(2, I1);                // e1
        F2 = DM(4, I1);                // a2d
        F5 = DM(6, I1);                // ka2
        F7 = DM(8, I1);                // a3d
        F6 = DM(4, I1);                // a2d again
        F4 = DM(0, I2);                // ic1
        F12 = DM(2, I2);               // ic2
        F11 = DM(I4, M2);              // x[0]
        F8 = F1 * F4;
        // sample 0: no sample before it
        F9 = F2 * F4, F3 = F11 - F12;
        F10 = F0 * F4;
        F13 = F3 * F6;
        F14 = F3 * F7, F4 = F8 + F13;
        F15 = F3 * F5, F11 = F9 + F14;
        F8 = F1 * F4, F12 = F11 + F12, F11 = DM(I4, M2);
        LCNTR = DK_BLOCK - 2, DO _dk_rbank_band_end UNTIL LCE;
            DK_RBANK_PAIR_SLOTS_0_TO_5;
_dk_rbank_band_end: F8 = F1 * F4, F12 = F11 + F12, F11 = DM(I4, M2);
        // sample 31
        DK_RBANK_PAIR_SLOTS_0_TO_5;
        F12 = F11 + F12;
        F11 = F10 + F15, F13 = DM(I5, M2);
        F11 = F11 + F13;
        DM(I0, M2) = F11;
        R3 = 0x219392ef;               // 1e-18
        DK_RBANK_FLUSH(F4);
        DK_RBANK_FLUSH(F12);
        DM(0, I2) = F4;
        DM(2, I2) = F12;
        MODIFY(I1, 10) (NW);
_dk_rbank_pairs_end: MODIFY(I2, 4) (NW);
    DK_SIMD_OFF;
    NOP;
    // the block: the even bands' sum plus the odd bands' sum
    I0 = M3;
    I4 = I3;
    F0 = DM(I0, M6);
    LCNTR = DK_BLOCK, DO _dk_rbank_out_end UNTIL LCE;
        F1 = DM(I0, M6);
        F2 = F0 + F1, F0 = DM(I0, M6);
_dk_rbank_out_end: DM(I4, M6) = F2;
    RTS;

.SECTION/DM seg_dmda;
// 64 words of input, each sample twice, then 64 words of sums and one spare, and room to start on an 8-byte boundary
.VAR _dk_rbank_scratch[132];
