/* wave_env.h: the second view of page 2, the machine's own envelope: ATK, DEC, SUS, REL, AMT and DEST of each track as page words (src/wave_env.c). The DSP
   reads them from `_dk_page_word` (src/dsp/wave.s), written by dk_dsp_link_page_word_set (docs/plans/machine-page-words.md). UI task only. */
#ifndef WAVE_ENV_H
#define WAVE_ENV_H
#include <dk/core/module.h>
#include <dk/page/page.h>

enum {
    WAVE_ENV_ATK,
    WAVE_ENV_DEC,
    WAVE_ENV_SUS,
    WAVE_ENV_REL,
    WAVE_ENV_AMT,
    WAVE_ENV_DEST,
    WAVE_ENV_WORDS
};
#define WAVE_ENV_DESTS 5 /* OFF, POS A, POS B, BLND, WARP */

void wave_env_load(void);
/* Page 2: the table view (src/pages.c) or the envelope view, switched by H. The page's seven local controls are numbered in knob order
   (A B C E F G H). */
void wave_env_page_draw(void *arg, const dk_page_frame *f);
void wave_env_page_event(void *arg, const dk_page_event *event);
#endif
