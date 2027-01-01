// Our words in the DSP's reply record: the one writer. The layout is [dsp.reply] of sdk/decl (dk_reply_words.inc): a word is the least
// significant bytes of four 24-bit samples, which nobody hears. Every other bit of the record stays as the firmware wrote it.
#ifndef DK_REPLY_INC
#define DK_REPLY_INC
#include "dk_reply_words.inc"

// Puts V into the reply word whose first DSP word P points at (the record + DK_REPLY_..._OFF). The word lies in three DSP
// words: byte 3 of the first, byte 0 of the second, bytes 1 and 2 of the third. Clobbers T and U; V and P keep their values.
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
#endif
