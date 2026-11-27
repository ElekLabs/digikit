/* stock_tune.h: knob A of XFADE's canvas pages edits the track's stock TUNE (dk_page_bind_stock, runtime 0.13.4), which the adapter folds
   into the voice's pitch. It needs the SDK's stock binding; for an SDK without it, drop this file: xfade.h then leaves A inert at the
   stock tune's rest value (__has_include). */
#ifndef XFADE_STOCK_TUNE_H
#define XFADE_STOCK_TUNE_H
#include <dk/gen/imports.h>
#include <dk/page/page.h>

#define XFADE_STOCK_TUNE 1

/* A edits the stock TUNE as the stock page does (FUNC octave snap, p-locks); on the overlay page the stock TUNE widget draws itself. */
static inline void xfade_stock_tune_bind(dk_page *page)
{
    dk_page_bind_stock(page, DK_PAGE_STOCK_TUNE, 0);
}

/* The stock TUNE on A in semitones: 0x4000 is 0, 256 a semitone. */
static inline int xfade_stock_tune_semitones(const dk_page_frame *f)
{
    return (f->params[0] - 0x4000) / 256;
}
#endif
