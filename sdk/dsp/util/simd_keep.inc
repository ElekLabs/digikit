// The S registers of a routine that computes under SIMD (dsp/util/simd.inc). A module keeps S0 .. S15, so its entry saves
// them and restores them before it returns.
//
// DK_KEEP_S_SAVE(BUF, PTR), DK_KEEP_S_RESTORE(BUF, PTR)
//   arguments:     BUF = 16 words of DM, PTR = an I register for the access (clobbered; L register 0). SIMD off.
//   instructions:  17 each
//
// The caller writes the trailing ";".

#define DK_KEEP_S_SAVE(BUF, PTR) \
    PTR = BUF; \
    DM(0, PTR) = S0; DM(1, PTR) = S1; DM(2, PTR) = S2; DM(3, PTR) = S3; DM(4, PTR) = S4; DM(5, PTR) = S5; DM(6, PTR) = S6; \
    DM(7, PTR) = S7; DM(8, PTR) = S8; DM(9, PTR) = S9; DM(10, PTR) = S10; DM(11, PTR) = S11; DM(12, PTR) = S12; \
    DM(13, PTR) = S13; DM(14, PTR) = S14; DM(15, PTR) = S15

#define DK_KEEP_S_RESTORE(BUF, PTR) \
    PTR = BUF; \
    S0 = DM(0, PTR); S1 = DM(1, PTR); S2 = DM(2, PTR); S3 = DM(3, PTR); S4 = DM(4, PTR); S5 = DM(5, PTR); S6 = DM(6, PTR); \
    S7 = DM(7, PTR); S8 = DM(8, PTR); S9 = DM(9, PTR); S10 = DM(10, PTR); S11 = DM(11, PTR); S12 = DM(12, PTR); \
    S13 = DM(13, PTR); S14 = DM(14, PTR); S15 = DM(15, PTR)
