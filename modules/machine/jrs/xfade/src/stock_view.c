/* stock_view.c: the module pool entry page 2 reads for the waveform (frames, peaks) of the track's stock SAMP. UI task only.
   SAMP OFF: entry 0, which the DSP plays then (src/dsp/stock_sample.inc). A stock slot has no peak source the module can read yet
   (docs/plans/xfade-stock-samp.md): page 2 then draws the normalized region with the markers and the playhead. */
#include "xfade.h"

static dk_sample_pool *view_pool;

void xfade_stock_view_init(dk_sample_pool *pool)
{
    view_pool = pool;
}

unsigned xfade_stock_view_entry(unsigned slot)
{
    return view_pool && slot == 0 ? 0u : DK_SAMPLE_POOL_ENTRIES;
}
