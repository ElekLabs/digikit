/* shot_piece.h: the frames of a START, END or loop word, and the frames a note plays from the frames of START and END. The peer voice and the
   waveform page use both; the SHARC voice (src/voice/dsp/shot.s, SHOT_START_END_FRAMES) writes the same rules. An END 2 or more frames after START is used as it is. An END at or before START gives the
   piece between them, from END to START (the PLAY mode still decides the direction). That piece is never shorter than the closest the knobs go:
   the frames of SHOT_MIN_GAP_RAW words, at least 2, at most the sample; at the end of the sample it moves back to lie inside it.
   An END one frame after START counts as that close too: one frame cannot loop, and a modulation that crosses passes it. */
#ifndef SHOT_PIECE_H
#define SHOT_PIECE_H
#include <stdint.h>
#include "shot_params.h"

/* The frame of a START, END or loop word (0 to 0x7f00, a word outside gives the end it passed): frames * word / 0x7f00 rounded, at most frames. In 32 bits. */
static inline __attribute__((always_inline)) uint32_t shot_frame_of(int32_t word, uint32_t frames)
{
    uint32_t w = word < 0 ? 0 : (uint32_t)word > 0x7f00u ? 0x7f00u : (uint32_t)word;
    uint32_t whole = frames / 32512u, rest = (frames % 32512u) * w;
    uint32_t f = whole * w + rest / 32512u;
    if (2 * (rest % 32512u) >= 32512u)
        ++f;
    return f > frames ? frames : f;
}

/* The shortest piece of a sample of `frames` frames: the frames of the closest the knobs go, at least 2, at most the sample. */
static inline __attribute__((always_inline)) uint32_t shot_least(uint32_t frames)
{
    /* the frames of SHOT_MIN_GAP_RAW of the 0x7f00 words of the sample; a tie rounds to even, as the SHARC voice's FIX does */
    const uint32_t per_frame = 0x7f00u / SHOT_MIN_GAP_RAW;
    uint32_t least = frames / per_frame, rest = frames % per_frame;
    least += rest > per_frame / 2 || (rest == per_frame / 2 && (least & 1));
    least = least < 2 ? 2 : least;
    return least > frames ? frames : least;
}

/* `start` and `end` are frames, at most `frames`; on return they are the first frame and the end frame (exclusive) of the piece. */
static inline __attribute__((always_inline)) void shot_piece(uint32_t *start, uint32_t *end,
                                                             uint32_t frames)
{
    uint32_t a = *start, b = *end;
    if (b > a + 1)
        return;
    uint32_t least = shot_least(frames);
    if (*end < a) {
        b = a;
        a = *end;
    }
    if (b - a < least) {
        b = frames - a > least ? a + least : frames;
        a = b - least;
    }
    *start = a;
    *end = b;
}
#endif
