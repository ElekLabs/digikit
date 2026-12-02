/* stock_view.c: what page 2 draws the waveform of the track's stock SAMP from. UI task only.
   A stock slot: its overview from the stock pool (dk_sample_stock_peaks, a device-test SDK addition: core/sample-pool reads the slot's
   file in the background), kept here so a draw while it is read again (another slot, or a new sample in the slot) keeps the last one of
   the same slot. SAMP OFF: the module pool's entry 0, which the DSP plays then (src/dsp/stock_sample.inc). */
#include "xfade.h"
#include "map.h"

static dk_sample_pool *view_pool;
static dk_sample_peak stock_bins[DK_SAMPLE_PEAK_BINS];
static unsigned stock_count, stock_of;
static uint32_t stock_frames;

void xfade_stock_view_init(dk_sample_pool *pool)
{
    view_pool = pool;
    stock_count = 0;
    stock_of = 0;
}

unsigned xfade_stock_view_entry(unsigned slot)
{
    return view_pool && slot == 0 ? 0u : DK_SAMPLE_POOL_ENTRIES;
}

const dk_sample_peak *xfade_stock_view_peaks(unsigned slot, unsigned *bins, uint32_t *frames)
{
    uint32_t n = 0;
    int32_t r;
    *bins = 0;
    *frames = 0;
    if (!slot)
        return 0;
    xfade_map_hint(slot);
    r = dk_sample_stock_peaks(slot, stock_bins, sizeof(stock_bins), &n);
    if (r > 0 && n) {
        stock_count = (unsigned)r;
        stock_frames = n;
        stock_of = slot;
    } else if (r < 0 || stock_of != slot) {
        if (r < 0 && stock_of == slot)
            stock_count = 0;
        return 0;
    }
    if (!stock_count)
        return 0;
    *bins = stock_count;
    *frames = stock_frames;
    return stock_bins;
}
