// digikit DSP kernels: the level of equally spaced bandpass bands of one resonance (filter/svf_coefs.inc takes it in ks).
//
// _dk_svf_level (private entry: CALL, returns with RTS):
//   in:    F13 = u, the frequency ratio of two neighbouring bands; F14 = k = 1 / Q.
//   out:   F15 = ks = k / S.
//   maths: S = the gain that the bands add up to at the centre of one of them: its own 1, two bands at each of the distances
//          1 to 3 and one at 4. t_d = 1 / sqrt(1 + Q^2 (u^d - u^-d)^2), S = 1 + 2 (t1 + t2 + t3) + t4. So S = 8 when u = 1,
//          and near 1 when the bands are far apart.
// Two terms at a time under SIMD: off on entry and on return; the caller keeps the S registers.
// Clobbers F0 .. F11, F15, the S registers of these, ASTAT. F13 and F14 are kept.
// Needs "dsp/util/recip.inc" and "dsp/util/simd.inc" included before this file.

.SECTION/PM seg_pmco;
_dk_svf_level:
    R11 = 0x40000000;                  // 2.0
    R4 = 0x3f800000;                   // 1.0
    DK_RECIP(F0, F14, F11, F9);        // Q
    F0 = F0 * F0;                      // Q^2
    DK_RECIP(F1, F13, F11, F9);        // 1 / u
    F2 = F13 - F1;                     // u - 1 / u
    F15 = F13 * F13;
    F3 = F1 * F1;
    F5 = F15 - F3;                     // u^2 - u^-2
    F15 = F15 * F13;
    F3 = F3 * F1;
    F6 = F15 - F3;                     // u^3 - u^-3
    F15 = F15 * F13;
    F3 = F3 * F1;
    F8 = F15 - F3;                     // u^4 - u^-4
    F2 = F2 * F2;
    F2 = F2 * F0;
    F2 = F2 + F4;                      // 1 + Q^2 (u - 1/u)^2, d = 1
    F6 = F6 * F6;
    F6 = F6 * F0;
    F6 = F6 + F4;                      // d = 3
    F5 = F5 * F5;
    F5 = F5 * F0;
    F5 = F5 + F4;                      // d = 2
    F8 = F8 * F8;
    F8 = F8 * F0;
    F8 = F8 + F4;                      // d = 4
    S2 = R5;                           // PEx d = 1, PEy d = 2
    S6 = R8;                           // PEx d = 3, PEy d = 4
    R5 = 0x3f000000;                   // 0.5
    R7 = 0x3fc00000;                   // 1.5
    S5 = R5;
    S7 = R7;
    DK_SIMD_ON;
    NOP;
    DK_RSQRT(F1, F2, F5, F7, F9, F10);
    DK_RSQRT(F3, F6, F5, F7, F9, F10);
    DK_SIMD_OFF;
    NOP;
    R9 = S1;                           // t2
    R10 = S3;                          // t4
    F1 = F1 + F9;                      // t1 + t2
    F1 = F1 + F3;                      // + t3
    F1 = F1 + F1;
    F1 = F1 + F10;
    F1 = F1 + F4;                      // S
    DK_RECIP(F8, F1, F11, F9);
    F15 = F14 * F8;
    RTS;
