/* stock_sample.h: knob D of XFADE's canvas pages is the track's stock SAMP (dk_page_bind_stock with DK_PAGE_STOCK_SAMPLE, a device-test
   SDK addition): the stock SRC page runs its own sample list (a turn opens it, TRIG previews, YES / NO, FUNC + YES to the +Drive, quick
   assign), its p-locks and the LFO's Sample Slot. The DSP reads the slot from the frame (src/dsp/stock_sample.inc). */
#ifndef XFADE_STOCK_SAMPLE_H
#define XFADE_STOCK_SAMPLE_H
#include <dk/gen/imports.h>
#include <dk/page/page.h>
#include <dk/sample/pool.h>

#define XFADE_SAMP_KNOB 3 /* D: the sample slot of a SAMPLE clone */

static inline void xfade_stock_sample_bind(dk_page *page)
{
    dk_page_bind_stock(page, DK_PAGE_STOCK_SAMPLE, XFADE_SAMP_KNOB);
}

/* The track's stock sample slot (bank << 7 | index; 0 is OFF) as the page frame holds the stock SAMP. */
static inline unsigned xfade_stock_slot(const dk_page_frame *f)
{
    return (unsigned)f->params[XFADE_SAMP_KNOB] & 0x3ffu;
}

/* src/stock_view.c, UI task: the pool entry page 2 reads for SAMP OFF (DK_SAMPLE_POOL_ENTRIES when none), and the overview of a stock
   slot (its bins and frames, 0 while it is read or when the slot is empty). */
void xfade_stock_view_init(dk_sample_pool *pool);
unsigned xfade_stock_view_entry(unsigned slot);
const dk_sample_peak *xfade_stock_view_peaks(unsigned slot, unsigned *bins, uint32_t *frames);
#endif
