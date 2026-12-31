/* The rules of src/shot_play.h. */
#include "shot_play.h"
#include <assert.h>

int main(void)
{
    /* each mode, REV first: backwards, a loop, loop points, the mode the screen shows */
    static const struct {
        int reverses, loops, points;
        unsigned shown;
    } mode[] = {
        {1, 0, 0, SHOT_PLAY_REV},      {1, 1, 0, SHOT_PLAY_REV_LOOP}, {0, 1, 0, SHOT_PLAY_FWD_LOOP},
        {0, 0, 0, SHOT_PLAY_FWD},      {0, 0, 0, SHOT_PLAY_FWD},      {0, 0, 0, SHOT_PLAY_FWD},
        {1, 1, 1, SHOT_PLAY_REV_LOOP}, {0, 1, 1, SHOT_PLAY_FWD_LOOP},
    };
    for (unsigned stored = 0; stored < sizeof mode / sizeof mode[0]; stored++) {
        unsigned m = shot_play_of(stored);
        assert(shot_play_reverses(m) == mode[m].reverses);
        assert(shot_play_loops(m) == mode[stored].loops);
        assert(shot_play_uses_loop_points(m) == mode[m].points);
        assert(shot_play_shown(m) == mode[m].shown);
    }

    /* A moved value (an LFO, a CC, a lock) on a sound of an older project, against main, where PLAY ended at FWD and everything above was FWD: the same up to two units
       above FWD, a new loop from three units above (6 and 7). The host of the voices clamps the moved value to 0 .. 7. */
    for (int base = SHOT_PLAY_REV; base <= SHOT_PLAY_FWD; base++)
        for (int move = -7; move <= 7; move++) {
            int value = base + move < 0 ? 0 : base + move > 7 ? 7 : base + move;
            int on_main = base + move < 0 ? 0 : base + move > 3 ? 3 : base + move;
            assert(shot_play_of((unsigned)value) == (unsigned)(base + move >= 6 ? value : on_main));
        }
    /* a new loop moved down, from 0 units to 7: itself, FWD three times, then the loops of older sounds and REV */
    static const unsigned from_forward[8] = {7, 6, 3, 3, 3, 2, 1, 0};
    static const unsigned from_reverse[8] = {6, 3, 3, 3, 2, 1, 0, 0};
    for (int down = 0; down < 8; down++) {
        assert(shot_play_of((unsigned)(7 - down)) == from_forward[down]);
        assert(shot_play_of((unsigned)(down > 6 ? 0 : 6 - down)) == from_reverse[down]);
    }
    return 0;
}
