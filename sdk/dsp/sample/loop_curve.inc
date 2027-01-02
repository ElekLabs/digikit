// The curve of a loop's fade, equal power, as two quadratics so that no table is needed. The one place that chooses it.
//   t       the place in the fade, Q31: 0 = only what goes out, towards 1 = only what comes in
//   out     1 - t + b t (1 - t)        in = t + b t (1 - t)        with b = 4 (sqrt(1/2) - 1/2)
// _dk_loop_curve (private entry: CALL, returns with RTS): R0 = t of the first step, R1 = t's step. Returns what the mixers
// (sample/loop_mix.inc) take: R8, R9, R10 = the weight out, its step and the step of the step; R11, R12, R13 = the same
// for the weight in. All arithmetic wraps and rounds down, so a model can give the same numbers.
// Clobbers R2, R4-R6, R8-R13.

#ifndef DK_SAMPLE_LOOP_CURVE_INC
#define DK_SAMPLE_LOOP_CURVE_INC

#define DK_LOOP_CURVE_BEND 0x6a09e668

.SECTION/PM seg_pmco;
_dk_loop_curve:
    R4 = DK_LOOP_CURVE_BEND;
    R2 = R1 * R1 (SSF);
    R5 = 0x7fffffff;
    R5 = R5 - R0;
    R6 = R0 * R5 (SSF);
    R6 = R6 * R4 (SSF);                   // b t (1 - t)
    R8 = R5 + R6;
    R11 = R0 + R6;
    R6 = R0 * R1 (SSF);
    R6 = R6 + R6;
    R6 = R1 - R6;
    R6 = R6 - R2;
    R6 = R6 * R4 (SSF);                   // its first step: b (h - 2 t h - h h)
    R9 = R6 - R1;
    R12 = R6 + R1;
    R2 = R2 * R4 (SSF);
    R2 = R2 + R2;
    R10 = -R2;
    R13 = -R2;
    RTS;

#endif
