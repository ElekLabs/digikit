/* The rules of src/shot_play.h. */
#include "shot_play.h"
#include <assert.h>

int main(void)
{
    /* each mode, REV first: backwards, loop points, the mode after a turn of PLAY, the switch of a turn of LOOP or XFD */
    static const struct {
        int reverses, points;
        unsigned turned, after, other_to_zero;
    } mode[] = {
        {1, 0, SHOT_PLAY_REV, SHOT_PLAY_REV, 0},
        {1, 0, SHOT_PLAY_REV_LOOP_PLUS, SHOT_PLAY_REV_LOOP_PLUS, 1},
        {0, 0, SHOT_PLAY_FWD_LOOP_PLUS, SHOT_PLAY_FWD_LOOP_PLUS, 1},
        {0, 0, SHOT_PLAY_FWD, SHOT_PLAY_FWD, 0},
        {1, 1, SHOT_PLAY_REV_LOOP_PLUS, SHOT_PLAY_REV_LOOP_PLUS, 0},
        {0, 1, SHOT_PLAY_FWD_LOOP_PLUS, SHOT_PLAY_FWD_LOOP_PLUS, 0},
    };
    for (unsigned m = 0; m < sizeof mode / sizeof mode[0]; m++) {
        assert(shot_play_reverses(m) == mode[m].reverses);
        assert(shot_play_uses_loop_points(m) == mode[m].points);
        assert(shot_play_turned(m) == mode[m].turned);
        shot_play_switch to = shot_play_loop_turned(m);
        assert(to.play == mode[m].after && to.other_to_zero == (int)mode[m].other_to_zero);
    }
    return 0;
}
