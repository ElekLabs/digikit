/* core/voice-pool: the VOICES switch. `voice_pool_info` is the module's entry in the image's info table: word 0 the address of voice_pool_ctl,
   word 1 the version (1). The allocator is pool.c, the hooks hooks.s. */
#include <stdint.h>

#include "pool.h"

#pragma GCC optimize("no-jump-tables")

/* Key 0..15: the VOICES of that track; val 1..16 sets it, another value changes nothing; returns the old count (1 to 16). Key 16..31: the PARA of
   track key - 16; val 0..4 (VP_PARA_*) sets it; returns the old mode. RAM only, VOICES 1 and PARA OFF at every boot. Other keys return 0. */
uint32_t voice_pool_ctl(uint32_t key, uint32_t val)
{
    if (key >= 16u && key < 32u) {
        uint32_t old = vp_para[key - 16u];
        if (val <= VP_PARA_DIST_RTRG)
            vp_para[key - 16u] = (uint8_t)val;
        return old;
    }
    if (key > 15u)
        return 0;
    uint32_t old = vp_voices[key] > 1 ? vp_voices[key] : 1u;
    if (val >= 1u && val <= 16u)
        vp_voices[key] = (uint8_t)val;
    return old;
}

const uint32_t voice_pool_info[2] = {(uint32_t)voice_pool_ctl, 1u};
