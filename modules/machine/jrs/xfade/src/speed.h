/* speed.h: XFADE's SPEED knob beyond the DSP (src/speed.c): FUNC + turn snaps to bar lengths of the loop region at the tempo, the page label of a
   value, and the tempo the DSP's synced band reads (page word XFADE_PW_TEMPO, src/dsp/speed.inc). */
#ifndef XFADE_SPEED_H
#define XFADE_SPEED_H
#include <stdint.h>
#include <dk/core/module.h>
#include <dk/page/page.h>

/* Declares SPEED (fine plain turn, the FUNC step) and starts the tempo forwarding; xfade_speed_close stops it. */
void xfade_speed_open(dk_module_ctx *ctx, dk_param *speed);
void xfade_speed_close(void);
/* A page draw saw the track's region: the frames of its sample at 48 kHz (0: none known) and the frame's STRT and LEN words. */
void xfade_speed_seen(const dk_page_frame *f, uint32_t frames);
/* The FUNC step (dk_param_step): the next bar length in the turn's direction, the value itself at the end. */
int32_t xfade_speed_step(void *arg, int32_t raw, int32_t delta);
/* The plain turn (dk_param_plain): inside the free range, stopping at its ends; from a bar length, the free value of the speed it plays, then the turn. */
int32_t xfade_speed_plain(void *arg, int32_t raw, int32_t delta);
/* The label of a SPEED value: "1/4B" .. "8BAR" for a bar length, "0" within half a unit of 0, else the signed unit (-64 .. +57). */
const char *xfade_speed_text(int32_t raw, char out[6]);
#endif
