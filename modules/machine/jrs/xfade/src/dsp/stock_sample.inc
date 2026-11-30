// stock_sample.inc: XFADE plays the track's stock sample slot (device-test build). Knob D is the stock SAMP (dk_page_bind_stock with
// DK_PAGE_STOCK_SAMPLE, src/stock_sample.h): the firmware runs its own list, preview, +Drive and quick assign, its p-locks and the LFO's
// Sample Slot, and writes the slot into the frame's knob 3 of the track. The note-on reads it there (as the stock one-shot latches it at
// the trig) and the slot's record in the stock DSP slot table (finding 15: startL, startR, length in bytes per channel, rate, stereo byte;
// the PCM at the stock pool base plus the start, packed PCM16 planes like a pool entry's). Empty this file (and drop src/stock_sample.h)
// for an SDK without the stock binding: the module then plays the pool entry of slot 0 only.
#ifndef XFADE_STOCK_SAMPLE_INC
#define XFADE_STOCK_SAMPLE_INC
#include "xfade-adapter-dt2.inc"
.EXTERN _fw_frame;
.EXTERN _fw_sample_slots;
.EXTERN _fw_sample_base;
#define XFADE_STOCK_SAMPLE 1
// The knob of the sample slot on a SAMPLE clone (devices/digitakt-ii.toml [[modules.knobs.reserved]]); below ADM_PARAM_GROUP, so no gap.
#define XFADE_STOCK_KNOB 3

// R0 = the sample slot of the track (word DK_IN_W_TRACK of the voice input I2): the frame copy's halfword ADM_PARAM_BASE + ADM_PARAM_STRIDE t +
// XFADE_STOCK_KNOB, the sample number bits (& 0x3ff). The frame is read as core/services/machines' dispatch reads it (`_dv_gloc`: 1025
// halfwords, so tracks 10 to 16 too). Clobbers R1, R2, I4; then I4 = R12 (the parameter words) again.
#define XFADE_STOCK_SLOT \
    R0 = DM(DK_IN_W_TRACK, I2); \
    R1 = ADM_PARAM_STRIDE; \
    R0 = R0 * R1 (SSI); \
    R1 = ADM_PARAM_BASE; \
    R0 = R0 + R1; \
    R1 = XFADE_STOCK_KNOB; \
    R0 = R0 + R1; \
    R1 = FEXT R0 BY 0:1; \
    R1 = LSHIFT R1 BY 4; \
    R2 = 0x7fe; \
    R0 = R0 AND R2; \
    R0 = LSHIFT R0 BY 1; \
    R2 = _fw_frame; \
    R0 = R0 + R2; \
    I4 = R0; \
    NOP; \
    NOP; \
    NOP; \
    R2 = DM(0, I4); \
    R0 = 0x400; \
    R1 = R1 OR R0; \
    R0 = FEXT R2 BY R1; \
    R1 = 0x3ff; \
    R0 = R0 AND R1; \
    I4 = R12; \
    NOP; \
    NOP; \
    NOP

// Bind the slot in R0 (1 .. 0x3ff) to the voice state I3: frames (the length >> 1), the rate (48000 when the record has none), the planes
// as normal-word addresses of the DDR alias (0x10000000 + (byte - 0x80000000) / 4, finding 99; a mono slot reads one plane twice) and
// XFADE_ST_STOCK = 1. A slot above 0x3ff (the preview slot) or one with no length (empty, released or reset: finding 109) jumps to EMPTY
// with the voice done. Clobbers R0 to R3, R9, R10, I4 (I4 = R12 again).
#define XFADE_STOCK_BIND(EMPTY) \
    R1 = 0x400; \
    COMP(R0, R1); \
    IF GE JUMP EMPTY; \
    R1 = LSHIFT R0 BY 2; \
    R1 = R1 + R0; \
    R2 = _fw_sample_slots; \
    R2 = LSHIFT R2 BY -2; \
    R1 = R1 + R2; \
    I4 = R1; \
    NOP; \
    NOP; \
    NOP; \
    R9 = DM(0, I4); \
    R10 = DM(1, I4); \
    R1 = DM(2, I4); \
    R2 = DM(3, I4); \
    R3 = DM(4, I4); \
    I4 = R12; \
    R1 = LSHIFT R1 BY -1; \
    R1 = PASS R1; \
    IF EQ JUMP EMPTY; \
    DM(XFADE_ST_FRAMES, I3) = R1; \
    R1 = 48000; \
    R2 = PASS R2; \
    IF EQ R2 = PASS R1; \
    DM(XFADE_ST_RATE_HZ, I3) = R2; \
    R0 = _fw_sample_base; \
    R1 = 0x80000000; \
    R0 = R0 - R1; \
    R9 = R9 + R0; \
    R9 = LSHIFT R9 BY -2; \
    R10 = R10 + R0; \
    R10 = LSHIFT R10 BY -2; \
    R1 = 0x10000000; \
    R9 = R9 + R1; \
    R10 = R10 + R1; \
    R1 = 0xff; \
    R3 = R3 AND R1; \
    IF EQ R10 = PASS R9; \
    DM(XFADE_ST_BASE_L, I3) = R9; \
    DM(XFADE_ST_BASE_R, I3) = R10; \
    R0 = 1; \
    DM(XFADE_ST_STOCK, I3) = R0
#endif
