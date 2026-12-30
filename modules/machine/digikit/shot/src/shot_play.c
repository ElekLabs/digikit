#include "shot_play.h"

int shot_play_reverses(unsigned play)
{
    return play == SHOT_PLAY_REV || play == SHOT_PLAY_REV_LOOP || play == SHOT_PLAY_REV_LOOP_PLUS;
}

int shot_play_uses_loop_points(unsigned play)
{
    return play == SHOT_PLAY_REV_LOOP_PLUS || play == SHOT_PLAY_FWD_LOOP_PLUS;
}

unsigned shot_play_shown(unsigned play)
{
    if (play == SHOT_PLAY_REV_LOOP_PLUS)
        return SHOT_PLAY_REV_LOOP;
    return play == SHOT_PLAY_FWD_LOOP_PLUS ? SHOT_PLAY_FWD_LOOP : play;
}

static unsigned newer_loop(unsigned play)
{
    if (play == SHOT_PLAY_REV_LOOP)
        return SHOT_PLAY_REV_LOOP_PLUS;
    return play == SHOT_PLAY_FWD_LOOP ? SHOT_PLAY_FWD_LOOP_PLUS : play;
}

unsigned shot_play_turned(unsigned turned)
{
    return newer_loop(turned);
}

shot_play_switch shot_play_loop_turned(unsigned play)
{
    shot_play_switch to = {newer_loop(play), newer_loop(play) != play};
    return to;
}
