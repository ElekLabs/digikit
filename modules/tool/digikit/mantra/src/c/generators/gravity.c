/* gravity: see gravity.h. */
#include "gravity.h"

#define BAR 16u

/* Each row is a permutation of the 16 places of a bar. */
static const uint8_t orders[GRAVITY_MAPS][BAR] = {
    /* four on the floor: the downbeat, the other quarters, the offbeats of the eighths, then the 16ths */
    [GRAVITY_FLOOR] = {0, 8, 4, 12, 2, 6, 10, 14, 1, 3, 5, 7, 9, 11, 13, 15},
    /* offbeat-led: the offbeats of the eighths first, then the quarters, then the 16ths after a beat */
    [GRAVITY_OFFBEAT] = {2, 6, 10, 14, 0, 8, 4, 12, 3, 7, 11, 15, 1, 5, 9, 13},
    /* broken: syncopated places before the quarters */
    [GRAVITY_BROKEN] = {0, 6, 10, 3, 12, 8, 14, 4, 2, 11, 7, 15, 1, 9, 5, 13},
};

const uint8_t *gravity_order(uint32_t map)
{
    return orders[map < GRAVITY_MAPS ? map : GRAVITY_MAPS - 1];
}

void gravity_mask(const generator_params *params, uint32_t pass, uint32_t length,
                  uint8_t out[GENERATOR_MASK_BYTES])
{
    (void)pass;
    const uint8_t *order = gravity_order(params->variant);
    uint32_t bars = (length + BAR - 1) / BAR;
    uint32_t left = params->density;
    for (uint32_t place = 0; place < BAR; ++place) {
        for (uint32_t bar = 0; bar < bars && left > 0; ++bar) {
            uint32_t step = bar * BAR + order[place];
            if (step < length) {
                out[step >> 3] = (uint8_t)(out[step >> 3] | (1u << (step & 7)));
                --left;
            }
        }
    }
}
