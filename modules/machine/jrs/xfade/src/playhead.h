/* playhead.h: the page-2 playhead of XFADE (src/playhead.c): the frame the track's voice plays, from the track word its DSP stores
   (src/dsp/playhead.inc). It needs the SDK's track word (dk_dsp_link_track_word, core/dsp-link). For an SDK without it, drop this file and
   src/playhead.c (module.toml) and empty src/dsp/playhead.inc: pages.c and module.c then build without a playhead (__has_include). */
#ifndef XFADE_PLAYHEAD_H
#define XFADE_PLAYHEAD_H
#include <stdint.h>
#include <dk/core/module.h>

/* Opens the DSP link in init (without core/dsp-link there is no playhead). */
void xfade_playhead_open(dk_module_ctx *ctx);
void xfade_playhead_close(void);
/* The frame the voice of `track` plays (0 .. frames), or -1: none playing. */
int32_t xfade_playhead_frame(uint32_t track, uint32_t frames);
#endif
