// digikit DSP kernels: from frequency and resonance to the coefficients of one TPT state-variable band (filter/svf.inc,
// filter/rbank.inc). Compute only, so it also runs under SIMD, two bands at once.
//
// The level is part of a band's coefficients, because it follows from the resonance: ks = k times a level, k = 1 / Q. With
// level 1 the gain at the centre is 1 for every Q. A bank of equally spaced bands takes level = 1 / S (DK_SVF_SPACED_GAIN), so
// that the sum of its bands stays about 1 at a centre. S is in filter/svf_level.inc.
// DK_SVF_COEFS(KA1, E1, A2D, KA2, A3D, G, K, KS, T1, T2, CR, CF)
//   maths:         the record's coefficients from g, k and ks = k times the band's output gain (ks = k for unity peak gain):
//                  d = 1 + g (g + k), a1 = 1 / d, a2d = 2 g a1, a3d = g a2d, ka1 = ks a1, ka2 = ka1 g, e1 = 2 a1 - 1
//                  Operation order: d = g (g + k) + 1 (two roundings); a1 = DK_RECIP; a2d = g a1, a2d = a2d + a2d;
//                  a3d = g a2d; ka1 = ks a1; ka2 = ka1 g; e1 = a1 + a1, e1 = e1 - 1.
//   arguments:     KA1, E1, A2D, KA2, A3D = the five coefficient results; G = g, K = k and KS = ks (not changed); T1 and T2 =
//                  temporaries; CR and CF = one more temporary named by its R and F name (1.0 and 2.0 are loaded into it);
//                  all float registers distinct (E1 holds a1 until the end)
//   range:         g > 0 and k > 0; DK_RECIP needs 1 + g (g + k) in a normal range (no check)
//   instructions:  20
//   accuracy:      the reciprocal's, relative 2^-21 on a1; e1 = 2 a1 - 1 keeps |e1| < 1 (no worse than a1's rounding)
//
// Needs "dsp/util/recip.inc" included before this file. The caller writes the trailing ";".

#ifndef DK_SVF_COEFS_INC
#define DK_SVF_COEFS_INC

#define DK_SVF_COEFS(KA1, E1, A2D, KA2, A3D, G, K, KS, T1, T2, CR, CF) \
    T1 = G + K; \
    T1 = G * T1; \
    CR = 0x3f800000; \
    T1 = T1 + CF; \
    CR = 0x40000000; \
    DK_RECIP(E1, T1, CF, T2); \
    A2D = G * E1; \
    A2D = A2D + A2D; \
    A3D = G * A2D; \
    KA1 = KS * E1; \
    KA2 = KA1 * G; \
    E1 = E1 + E1; \
    CR = 0x3f800000; \
    E1 = E1 - CF

#endif
