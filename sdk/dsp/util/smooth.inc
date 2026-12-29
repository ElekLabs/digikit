// digikit DSP kernels: the knob smoother, one pole each block, with an exact arrival. The fx service smooths the knobs of every effect with it; a module uses
// it for a value that it computes itself. The time is 22 ms, that of the knobs of the stock machines.
//
// DK_SMOOTH_STEP(CUR, TGT, NEAR, A, K, D, M)
//   maths:         cur = cur + a (tgt - cur), a = 1 - exp(-32 / (48000 * 0.022)). cur = tgt exactly when the rest is at most near, or when the step no longer
//                  changes cur (float32 has no smaller step). near is 2^-12 of the largest distance since the last arrival: it follows the range of the value
//   arguments:     CUR = the value (in and out), TGT = its target, NEAR = the second word of state (in and out; 0 at the start), A = DK_SMOOTH_A,
//                  K = DK_SMOOTH_NEAR, D and M = temporaries (all F registers)
//   state:         CUR and NEAR, two words for each value
//   instructions:  16, once per block
//   accuracy:      63 % of a change after 33 blocks (22 ms); arrival after about 280 blocks (0.19 s)
//   jump:          set CUR to TGT before the step

#define DK_SMOOTH_A 0x3cf484d5
#define DK_SMOOTH_NEAR 0x39800000

#define DK_SMOOTH_STEP(CUR, TGT, NEAR, A, K, D, M) \
    D = TGT - CUR; \
    M = ABS D; \
    M = M * K; \
    NEAR = MAX(NEAR, M); \
    M = D * A; \
    M = CUR + M; \
    D = TGT - M; \
    D = ABS D; \
    COMP(D, NEAR); \
    IF LE M = PASS TGT; \
    COMP(M, CUR); \
    IF EQ M = PASS TGT; \
    CUR = PASS M; \
    COMP(CUR, TGT); \
    IF EQ NEAR = CUR - CUR
