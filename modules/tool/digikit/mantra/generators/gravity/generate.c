/* gravity: the beat-weight generator. Every step of a bar has a fixed weight from its place in the bar, and `density` picks the heaviest steps: raising it adds steps in the order of weight, so each
 * density is a groove. `map` is the weight map: four-on-the-floor, offbeat-led or broken. The pass does not change the pattern. Steps are 16ths and a bar is 16 steps; a longer track repeats
 * the bar, and a heavier place of every bar comes before a lighter one of any. */
#include "generator.h"
#include "gravity_params.h"

enum { BAR = 16 };

/* The places of a bar (0 to 15) heaviest first for each map: the order steps are added in. Each row is a permutation of the 16 places. */
static const uint8_t orders[3][BAR] = {
    /* four on the floor: the downbeat, the other quarters, the offbeats of the eighths, then the 16ths */
    [GRAVITY_MAP_FOUR_ON_THE_FLOOR] = {0, 8, 4, 12, 2, 6, 10, 14, 1, 3, 5, 7, 9, 11, 13, 15},
    /* offbeat-led: the offbeats of the eighths first, then the quarters, then the 16ths after a beat */
    [GRAVITY_MAP_OFFBEAT_LED] = {2, 6, 10, 14, 0, 8, 4, 12, 3, 7, 11, 15, 1, 5, 9, 13},
    /* broken: syncopated places before the quarters */
    [GRAVITY_MAP_BROKEN] = {0, 6, 10, 3, 12, 8, 14, 4, 2, 11, 7, 15, 1, 9, 5, 13},
};

void generate(const gravity_params *p, const dk_generator_inputs *in, uint8_t mask[16])
{
    const uint8_t *order = orders[p->map];
    uint32_t bars = (in->length + BAR - 1) / BAR;
    uint32_t left = (uint32_t)p->density;
    for (uint32_t place = 0; place < BAR; ++place) {
        for (uint32_t bar = 0; bar < bars && left > 0; ++bar) {
            uint32_t step = bar * BAR + order[place];
            if (step < in->length) {
                mask[step >> 3] = (uint8_t)(mask[step >> 3] | (1u << (step & 7)));
                --left;
            }
        }
    }
}
