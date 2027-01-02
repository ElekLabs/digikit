/* turn.h: what a turn of PLAY does under a note. The mode that is turned to plays at once, and the reading of the last block is left, to fade out under it
   (shot_fade.h). While such a fade runs, or a note that a marker ended plays out, the next turn waits. A note that is done takes it with nothing to fade.
   The SHARC voice has the same rule (src/voice/dsp/turn.inc); both are tested against tests/turn_ending_cases.txt. */
#ifndef SHOT_PEER_TURN_H
#define SHOT_PEER_TURN_H
#include <stdint.h>

typedef struct shot_turned {
    uint32_t mode;   /* the mode that plays */
    uint32_t leaves; /* 1: the reading of the last block is left */
} shot_turned;

/* `asked` and `playing` are modes of shot_play.h; `ending` and `fading` are the blocks left of the two short fades. */
static inline __attribute__((always_inline)) shot_turned shot_turn(uint32_t asked, uint32_t playing,
                                                                   uint32_t done, uint32_t ending,
                                                                   uint32_t fading)
{
    shot_turned out = {asked, 0};
    if (ending || (asked != playing && !done && fading))
        out.mode = playing;
    else
        out.leaves = asked != playing && !done;
    return out;
}
#endif
