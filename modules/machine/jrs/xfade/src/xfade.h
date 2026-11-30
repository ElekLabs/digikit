/* xfade.h: the internal header of the XFADE module. */
#ifndef XFADE_H
#define XFADE_H
#include <dk/core/module.h>
#include <dk/gen/machine.h>
#include <dk/platform/param.h>
#include <dk/sample/pool.h>
#include <dk/sample/view.h>
#include <dk/page/widgets.h>
#include <dk/platform/ui.h>
#include "xfade_params.h"
#include "sample_view.h"
#include "stock_sample.h"
#include "speed.h"
#if __has_include("stock_tune.h")
#include "stock_tune.h"
#else
/* no stock TUNE on A: an SDK without dk_page_bind_stock (stock_tune.h) */
#define XFADE_STOCK_TUNE 0
static inline void xfade_stock_tune_bind(dk_page *page)
{
    (void)page;
}
static inline int xfade_stock_tune_semitones(const dk_page_frame *f)
{
    (void)f;
    return 0;
}
#endif
#if __has_include("playhead.h")
#include "playhead.h"
#else
/* no playhead: an SDK without the track word (playhead.h) */
static inline void xfade_playhead_open(dk_module_ctx *ctx)
{
    (void)ctx;
}
static inline void xfade_playhead_close(void)
{
}
static inline int32_t xfade_playhead_frame(uint32_t track, uint32_t frames)
{
    (void)track;
    (void)frames;
    return -1;
}
#endif

extern sample_view xfade_samples; /* the pool view of both pages (module.c) */

void xfade_controls_draw(const dk_page_frame *f);
void xfade_range_draw(const dk_page_frame *f);
void xfade_range_event(const dk_page_event *event);

#endif
