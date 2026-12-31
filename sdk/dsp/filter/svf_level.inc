// digikit DSP kernels: the level of equally spaced bandpass bands of one resonance, for a bank of any number of them
// (filter/rbank.inc takes the level on its input).
//
// _dk_svf_level (private entry: CALL, returns with RTS):
//   in:    F13 = u, the frequency ratio of two neighbouring bands; F14 = k = 1 / Q; R8 = n, the number of bands, 2 or more.
//   out:   F15 = k / S.
//   maths: S = the gain that the bands add up to at the centre of the middle one (of an even number: the lower of the two).
//          Its own is 1; a band d steps away adds t_d = 1 / sqrt(1 + Q^2 (u^d - u^-d)^2). There are two bands at each distance
//          up to (n - 1) / 2 and, for an even n, one more at n / 2. So S = n when u = 1, and near 1 when the bands are far
//          apart. u^(n / 2) squared times Q^2 must stay in the float32 range.
//   instructions: about 20 and 25 for each distance.
// Clobbers F0 .. F3, F5 .. F12, F15, R4, R6, R8, ASTAT, the loop registers. F13 and F14 are kept.
// Needs "dsp/util/recip.inc" included before this file.

.SECTION/PM seg_pmco;
_dk_svf_level:
    R11 = 0x40000000;                  // 2.0
    R4 = 0x3f800000;                   // 1.0
    R5 = 0x3f000000;                   // 0.5
    R7 = 0x3fc00000;                   // 1.5
    DK_RECIP(F0, F14, F11, F9);        // Q
    F0 = F0 * F0;                      // Q^2
    DK_RECIP(F1, F13, F11, F9);        // 1 / u
    F2 = PASS F13;                     // u^d
    F3 = PASS F1;                      // u^-d
    F15 = PASS F4;                     // S: the middle band itself
    R8 = R8 - 1;                       // the other bands
    R6 = LSHIFT R8 BY -1;              // the distances with two bands
    R8 = R8 - R6;                      // all distances
    LCNTR = R8, DO _dk_svf_level_end UNTIL LCE;
        F12 = F2 - F3;
        F12 = F12 * F12;
        F12 = F12 * F0;
        F12 = F12 + F4;                // 1 + Q^2 (u^d - u^-d)^2
        DK_RSQRT(F8, F12, F5, F7, F9, F10);
        R6 = R6 - 1;
        IF GE F8 = F8 + F8;            // two bands at this distance
        F15 = F15 + F8;
        F2 = F2 * F13;
_dk_svf_level_end: F3 = F3 * F1;
    DK_RECIP(F8, F15, F11, F9);
    F15 = F14 * F8;
    RTS;
