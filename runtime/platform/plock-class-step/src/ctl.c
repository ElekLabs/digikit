/* core/plock-class-step: the TUNE SNAP switch. `plock_class_step_info` is the module's entry in the image's info table: word 0 is the address of
   plock_class_step_ctl, word 1 the version (1). The hooks are in hook.s and trk.s. */
#include <stdint.h>

#pragma GCC optimize("no-jump-tables")

extern volatile uint8_t
    plock_tune_semi; /* hook.s: 0 OCT (stock octave snap), 1 SEMI (whole semitones) */

/* Key 0 is TUNE SNAP: val 0 OCT, 1 SEMI, another value changes nothing; returns the old value. RAM only, OCT at every boot. Other keys return 0. */
uint32_t plock_class_step_ctl(uint32_t key, uint32_t val)
{
    if (key != 0u)
        return 0;
    uint32_t old = plock_tune_semi ? 1u : 0u;
    if (val < 2u)
        plock_tune_semi = (uint8_t)val;
    return old;
}

const uint32_t plock_class_step_info[2] = {(uint32_t)plock_class_step_ctl, 1u};
