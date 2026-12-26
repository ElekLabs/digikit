// Row word 23 of the voice registry (core/dsp-voice), the adapter's state since the load: the runtime writes 0 when it publishes the row. Bits 0 to 15 are the tracks
// whose state the adapter has zeroed (bit t). Bit 31 (DK_ROW_STEREO) says that a render of the row has returned DK_STEREO: the DT2 dispatch code sets it and the
// block hook reads it (the pair gate, docs/findings/112).
#define DK_ROW_STATE 23
#define DK_ROW_STEREO 0x80000000

// The per-block active-slot bitmap and the output guard scan. The bitmap is built by the block hook of core/dsp-voice (`_dv_block`, one in each stub) once per block, after
// the last write of the type words and before the voice loop; the dispatch code of the machines service only reads it. The guard scan is used by the two dispatch files (they differ only in
// the constants).
//
// The bitmap (`_dv_active`, one word, built next to the mask when a row is registered): a slot takes the full path when its type has a row in the mask (`_dv_mask`: bit t, bit 31 for a
// type of 31 or more) or is 7 or more when the caller sets the floor bits in MSK (the breadcrumb layout: a type of 7 or more that no module registered writes a stage 3 breadcrumb);
// every other slot goes back to the stock renderer after one bit test. The word is read with `LSHIFT BY n` so that the slot's bit lands in the sign: the track layout has one bit per
// voice (bit v, both voices of a track; n = 31 - v = R14 - 1), the slot layout one bit per slot (bit 16 + v; n = 15 - v = R15 - 1). A slot whose bit is set takes the unchanged full
// path, which reads the type again.

// One 16-bit field (POSHALF 0 or 16) of a type word: the bit of the slot S is bit min(type, 31) of MSK (the mask with the floor bits set), deposited
// as LEN bits at PBASE + PSTEP * S of ACC (LEN 2 and PSTEP 2: two voices per slot; LEN 1 and PSTEP 1: one). CNT holds 31. Clobbers TMP.
//
// With DV_ACTIVE_ONE_BIT defined (LEN 1) the field is the low bit of the mask shifted down by the type (a shift by a negative count), which saves the sign
// extension: 5 instructions a slot, not 6. A field of 2 or more bits needs the replicated sign, so it keeps the 6-instruction form.
#ifdef DV_ACTIVE_ONE_BIT
#define DV_ACTIVE_SLOT(WORD, POSHALF, S, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP) \
    TMP = FEXT WORD BY POSHALF:16; \
    TMP = MIN(TMP, CNT); \
    TMP = -TMP; \
    TMP = LSHIFT MSK BY TMP; \
    ACC = ACC OR FDEP TMP BY (PBASE + PSTEP * (S)):LEN;
#else
#define DV_ACTIVE_SLOT(WORD, POSHALF, S, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP) \
    TMP = FEXT WORD BY POSHALF:16; \
    TMP = MIN(TMP, CNT); \
    TMP = CNT - TMP; \
    TMP = LSHIFT MSK BY TMP; \
    TMP = ASHIFT TMP BY -31; \
    ACC = ACC OR FDEP TMP BY (PBASE + PSTEP * (S)):LEN;
#endif

#define DV_ACTIVE_WORD(OFFSET, S, WORD, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP) \
    WORD = DM(OFFSET, I4); \
    DV_ACTIVE_SLOT(WORD, 0, S, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP) \
    DV_ACTIVE_SLOT(WORD, 16, S + 1, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP)

// ACC = the bitmap of 16 slots from 8 words of type halves at the byte address in I4 (the low half of a word is the even slot), unrolled (every field
// position is a constant). In: MSK; ACC = 0; I4 = the first word. WORD, TMP, CNT are scratch (CNT is set here). No loop and no modify register: the pinned
// context is not set when this runs on the first voice.
#define DV_ACTIVE_BUILD(WORD, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP) \
    CNT = 31; \
    DV_ACTIVE_WORD(0, 0, WORD, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP) \
    DV_ACTIVE_WORD(1, 2, WORD, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP) \
    DV_ACTIVE_WORD(2, 4, WORD, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP) \
    DV_ACTIVE_WORD(3, 6, WORD, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP) \
    DV_ACTIVE_WORD(4, 8, WORD, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP) \
    DV_ACTIVE_WORD(5, 10, WORD, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP) \
    DV_ACTIVE_WORD(6, 12, WORD, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP) \
    DV_ACTIVE_WORD(7, 14, WORD, TMP, CNT, MSK, ACC, LEN, PBASE, PSTEP)

// The output guard's scan: BIG = the largest magnitude (sign bit cleared) of COUNT words (2 or more) at the address in PTR (post-incremented by M6 = 1).
// One load and one AND per instruction pair: the load of word i+1 shares the instruction of the AND of word i, so a word costs 2 instructions, not 3.
// In: PTR, COUNT, MASK = 0x7fffffff, BIG = 0. Clobbers A, B, COUNT and LCNTR. The result in BIG is the one of the three-instruction loop.
#define DV_GUARD_SCAN(LOOP, PTR, COUNT, A, B, MASK, BIG) \
    A = DM(PTR, M6); \
    COUNT = COUNT - 1; \
    LCNTR = COUNT, DO LOOP UNTIL LCE; \
        B = A AND MASK, A = DM(PTR, M6); \
LOOP:   BIG = MAX(BIG, B); \
    B = A AND MASK; \
    BIG = MAX(BIG, B);
