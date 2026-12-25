/**
 * @file dk/platform/dsp_link.h
 *
 * The DSP link calls your function on each audio block with the last reply of the DSP.
 *
 * Use it to read what the DSP sends back. Call `dk_dsp_link_open` in `init`, then give your function to `dk_dsp_link_set_tick` (<dk/dsp_link/gen/imports.h>). There is one function for the whole device; 0 turns it off.
 * The function is `void cb(const volatile uint16_t *rec)`. It runs in the audio block interrupt, so it must be short and must not allocate or log. Set it to 0 in `fini`.
 *
 * Limits: it needs core/dsp-link. Without it, `dk_dsp_link_open` returns DK_E_MISSING. */
#ifndef DK_DSP_LINK_H
#define DK_DSP_LINK_H
#include <dk/core/module.h>
#endif
