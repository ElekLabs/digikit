/* gravity: each step of a bar has a fixed weight, and `density` picks the heaviest.
 * A higher density adds steps in weight order. `map` selects the weights.
 * The pass changes nothing. A bar is 16 steps and repeats on a longer track.
 * A heavier place in any bar comes before a lighter place in every bar. */
#include "generator.h"
#include "gravity_params.h"

enum { BAR = 16 };

/* For each map, the 16 places of a bar in the order that density adds them. */
static const uint8_t orders[3][BAR] = {
    /* four on the floor: the downbeat, the other quarters, the offbeats of the eighths, then the 16ths */
    [GRAVITY_MAP_FOUR_ON_THE_FLOOR] = {0, 8, 4, 12, 2, 6, 10, 14, 1, 3, 5, 7, 9, 11, 13, 15},
    /* offbeat-led: the offbeats of the eighths first, then the quarters, then the 16ths after a beat */
    [GRAVITY_MAP_OFFBEAT_LED] = {2, 6, 10, 14, 0, 8, 4, 12, 3, 7, 11, 15, 1, 5, 9, 13},
    /* broken: syncopated places come before the quarters */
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
