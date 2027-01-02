/* ending.h: whether a marker ends a one-shot, which then reads on for the short fade (shot_fade.h): the cursor is outside the range, or END has come down and
   the block reaches it. The SHARC voice has the same rule (src/voice/dsp/ending.inc); both are tested against tests/turn_ending_cases.txt. */
#ifndef SHOT_PEER_ENDING_H
#define SHOT_PEER_ENDING_H
#include <stdint.h>

/* The frames ahead of the cursor that END may not come into: the window of the SHARC reader (DK_SAMPLE_FINE_FRAMES_AHEAD), which both voices keep. */
#define SHOT_END_AHEAD 3

/* [lo, hi) is the range of this block, `last` the end of the last block's, `travel` the frames the block can move, rounded up. */
static inline __attribute__((always_inline)) uint32_t shot_ends(uint32_t reverse, int32_t index,
                                                                int32_t lo, int32_t hi,
                                                                int32_t last, int32_t travel)
{
    return index < lo || index >= hi ||
           (!reverse && hi < last && index + travel + SHOT_END_AHEAD >= hi);
}
#endif
