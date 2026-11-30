/* The page-2 playhead of XFADE (playhead.h). */
#include "playhead.h"
#include <dk/platform/dsp_link.h>

static dk_dsp_link *g_link; /* 0: no core/dsp-link, no playhead */

void xfade_playhead_open(dk_module_ctx *ctx)
{
    if (dk_dsp_link_open(ctx, &g_link) != DK_OK)
        g_link = 0;
}

void xfade_playhead_close(void)
{
    g_link = 0;
}

/* The frame the track's voice plays (its fraction of the sample in Q24 + 1, stored by the DSP as the track word, sdk/dsp/contract/dk_track_word.inc), or -1:
   none playing. A block without a render carries no track words, so the last value is kept for a few draws (no blinking). */
#define PLAY_HOLD 3
static uint32_t play_last[16];
static uint8_t play_hold[16];

int32_t xfade_playhead_frame(uint32_t track, uint32_t frames)
{
    uint32_t w = 0;
    int32_t r;
    if (track >= 16)
        return -1;
    r = g_link ? dk_dsp_link_track_word(g_link, track, &w) : DK_E_MISSING;
    if (r == DK_OK) {
        play_last[track] = w;
        play_hold[track] = PLAY_HOLD;
    } else if (play_hold[track]) {
        play_hold[track]--;
        w = play_last[track];
    }
    if (!w || w - 1 > (1u << 24))
        return -1;
    return (int32_t)(((uint64_t)(w - 1) * frames) >> 24);
}
