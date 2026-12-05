/* core/voice-pool: the VOICES switch. `voice_pool_info` is the module's entry in the image's info table: word 0 the address of voice_pool_ctl,
   word 1 the version (1). The allocator is pool.c, the hooks hooks.s. */
#include <stdint.h>

#include "pool.h"

#pragma GCC optimize("no-jump-tables", "no-tree-loop-distribute-patterns")

/* Key 0..15: the VOICES of that track; val 0 sets DYN, 1..16 reserves that many voices unless the other tracks' reservations and it would be
   over 16, another value changes nothing; returns the old value (0 DYN, 1 to 16). Key 16..31: the PARA of
      track key - 16; val 0..4 (VP_PARA_*) sets it; returns the old mode. Key 32..47: the ANALOG of track key - 32 (0..127). Key 48..63: the virtual
   voices of track key - 48: 4, 5, 6 or 8, | 0x80 for BACKTRACK or | 0x40 for RANDOM. Key 64: ANALOG of every track (returns track 1's old value). RAM only, VOICES 1 (each track reserves its home voice),
   PARA OFF, ANALOG 0 and 6 round-robin voices at every boot. Other keys return 0. */
void vp_edit_start(
    void); /* edit.c: NOTE EDIT's key poll, from the first call (the DIGIKIT menu's at boot) */

uint32_t voice_pool_ctl(uint32_t key, uint32_t val)
{
    vp_edit_start();
    if (key >= 32u && key < 48u) {
        uint32_t old = vp_analog[key - 32u];
        if (val <= 127u)
            vp_analog[key - 32u] = (uint8_t)val;
        return old;
    }
    if (key >= 48u && key < 64u) {
        uint32_t t = key - 48u,
                 old = vp_vcm_count(t) | (vp_vcm[t] & (VP_VCM_BACKTRACK | VP_VCM_RANDOM)),
                 n = val & 0x3fu;
        if (val <= 0xffu && (n == 4u || n == 5u || n == 6u || n == 8u))
            vp_vcm[t] = (uint8_t)val;
        return old;
    }
    if (key == 64u) {
        uint32_t old = vp_analog[0];
        if (val <= 127u)
            for (uint32_t t = 0; t < 16u; t++)
                vp_analog[t] = (uint8_t)val;
        return old;
    }
    if (key >= 16u && key < 32u) {
        uint32_t old = vp_para[key - 16u];
        if (val <= VP_PARA_DIST_RTRG)
            vp_para[key - 16u] = (uint8_t)val;
        return old;
    }
    if (key > 15u)
        return 0;
    uint32_t old = vp_reserve(key), others = 0;
    for (uint32_t t = 0; t < 16u; t++)
        if (t != key)
            others += vp_reserve(t);
    if (val == 0u)
        vp_voices[key] = VP_DYN;
    else if (val <= 16u && others + val <= 16u)
        vp_voices[key] = (uint8_t)val;
    return old;
}

const uint32_t voice_pool_info[2] = {(uint32_t)voice_pool_ctl, 1u};
