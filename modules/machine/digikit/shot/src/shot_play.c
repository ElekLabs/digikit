#include "shot_play.h"

unsigned shot_play_shown(unsigned play)
{
    if (play == SHOT_PLAY_REV_LOOP_PLUS)
        return SHOT_PLAY_REV_LOOP;
    return play == SHOT_PLAY_FWD_LOOP_PLUS ? SHOT_PLAY_FWD_LOOP : play;
}
