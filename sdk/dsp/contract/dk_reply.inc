// Our bytes in the DSP's reply record: the writers. The layout is [dsp.reply] of sdk/decl (dk_reply_words.inc). The firmware reads or sends to USB
// every byte of the record but the two at DK_REPLY_WHO_DSP_BYTE and DK_REPLY_BEAT_DSP_BYTE. Every byte of a slot row is audio on USB, so a row takes our
// words only while somebody asks, in the least significant byte of some 24-bit samples.
#ifndef DK_REPLY_INC
#define DK_REPLY_INC
#include "dk_reply_words.inc"

// Puts V into the row word whose first DSP word P points at (the record + DK_REPLY_..._OFF). The word lies in three DSP words: byte 3 of the
// first, byte 0 of the second, bytes 1 and 2 of the third. Clobbers T and U; V and P keep their values.
#define DK_REPLY_PUT(P, V, T, U) \
    T = DM(0, P); \
    T = LSHIFT T BY 8; \
    T = LSHIFT T BY -8; \
    U = LSHIFT V BY 24; \
    T = T OR U; \
    DM(0, P) = T; \
    T = DM(1, P); \
    T = LSHIFT T BY -8; \
    T = LSHIFT T BY 8; \
    U = FEXT V BY 8:8; \
    T = T OR U; \
    DM(1, P) = T; \
    T = DM(2, P); \
    U = 4278190335; \
    T = T AND U; \
    U = LSHIFT V BY -16; \
    U = LSHIFT U BY 8; \
    T = T OR U; \
    DM(2, P) = T

// Who runs now: the byte goes into both reply records, so that it is there when the DSP stops inside a module. Only when the slot word
// DK_REPLY_WHO_SLOT is not 0 (`.EXTERN _dl_slots`): it holds the address of the two targets. Points the DAG register P at the byte of record N
// (0 this block's, 1 the one before's); T is a scratch R register. The site stores with its own `DM(0, P) = V (BW)`: the build checks a width
// modifier only in a statement with real registers.
#define DK_WHO_AT(P, T, N) \
    P = DM(_dl_slots + DK_REPLY_WHO_SLOT); \
    T = DM(N, P); \
    P = T

// The row number of a byte offset V into a table of rows of 96 bytes (the voices registry and the effect table: 24 words a row), for fewer than
// 32 rows: V / 32 is 3 n, and 33 n / 32 is n. Clobbers T.
#define DK_ROW_OF_96(V, T) \
    V = LSHIFT V BY -5; \
    T = LSHIFT V BY 3; \
    T = T + V; \
    T = T + V; \
    T = T + V; \
    V = LSHIFT T BY -5
#endif
