/* core/direct-jump: the switch. `direct_jump_info` is the module's entry in the image's info table: word 0 is the address of direct_jump_ctl, word 1 the
   version (1). The hooks are in jump.s. */
#include <stdint.h>

#pragma GCC optimize("no-jump-tables")

extern volatile uint8_t dj_on; /* jump.s: 0 off (stock change), 1 on */

/* Key 0 is the switch: val 0 off, 1 on, another value changes nothing; returns the old value. RAM only, 0 at every boot. Other keys return 0. */
uint32_t direct_jump_ctl(uint32_t key, uint32_t val)
{
    if (key != 0u)
        return 0;
    uint32_t old = dj_on ? 1u : 0u;
    if (val < 2u)
        dj_on = (uint8_t)val;
    return old;
}

const uint32_t direct_jump_info[2] = {(uint32_t)direct_jump_ctl, 1u};
