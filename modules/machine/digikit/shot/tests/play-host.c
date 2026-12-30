/* The rules of src/shot_play.h. */
#include "shot_play.h"
#include <assert.h>

int main(void)
{
    /* each mode, REV first: backwards, loop points, the mode the screen shows */
    static const struct {
        int reverses, points;
        unsigned shown;
    } mode[] = {
        {1, 0, SHOT_PLAY_REV}, {1, 0, SHOT_PLAY_REV_LOOP}, {0, 0, SHOT_PLAY_FWD_LOOP},
        {0, 0, SHOT_PLAY_FWD}, {1, 1, SHOT_PLAY_REV_LOOP}, {0, 1, SHOT_PLAY_FWD_LOOP},
    };
    for (unsigned m = 0; m < sizeof mode / sizeof mode[0]; m++) {
        assert(shot_play_reverses(m) == mode[m].reverses);
        assert(shot_play_uses_loop_points(m) == mode[m].points);
        assert(shot_play_shown(m) == mode[m].shown);
    }
    return 0;
}
