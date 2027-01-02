/**
 * @file dk/peer/frame_of_word.h
 *
 * The rule of `dk_frame_window_frame_of_word` as code that a voice of a peer CPU compiles into itself. Such a voice makes no call. Everything else calls `dk_frame_window_frame_of_word`.
 */
#ifndef DK_PEER_FRAME_OF_WORD_H
#define DK_PEER_FRAME_OF_WORD_H
#include <stdint.h>

/** `dk_frame_window_frame_of_word`, inline: `frames * word / 0x7f00` rounded to the nearest frame, at most `frames`; in 32 bits. */
static inline __attribute__((always_inline)) uint32_t dk_frame_of_word_inline(uint32_t frames,
                                                                              uint32_t word)
{
    uint32_t w = word > 0x7f00u ? 0x7f00u : word;
    uint32_t whole = frames / 32512u, rest = (frames % 32512u) * w;
    uint32_t f = whole * w + rest / 32512u;
    if (2 * (rest % 32512u) >= 32512u)
        ++f;
    return f > frames ? frames : f;
}
#endif
