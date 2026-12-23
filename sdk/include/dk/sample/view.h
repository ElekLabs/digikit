/* <dk/sample/view.h>: reusable sample-region drawing for native pages. The inputs are immutable overview peaks or windowed columns, never PCM. A Q8 zoom of 256 is 1x; the viewport keeps
   at least one frame per column. `dk_sample_view_rect_q8` follows START (0..127). Null peaks or zero bins still draw the centre line and the trim handles. Coordinates and labels stay
   the caller's policy.

   The code lives once in the system package (runtime/apps/ui-components/src/sample_view.c); a module reaches it through the imports declared below, and the host tests compile the same
   file. This header keeps the types, the constant and the declarations. */
#ifndef DK_SAMPLE_VIEW_H
#define DK_SAMPLE_VIEW_H
#include <dk/platform/canvas.h>
#include <dk/sample/pool.h>

#define DK_SAMPLE_ZOOM_ONE 256u /* Q8 zoom: 256 = 1x, no upper limit */

/** Inclusive plot rectangle. All waveform and marker writes clip to it. */
typedef struct dk_sample_view_rect {
    int32_t left, top, right, bottom;
} dk_sample_view_rect;

/** `value * n / d` without overflow of the 32-bit product (the low bits of `value` and `d` are dropped when the product would not fit). */
uint32_t dk_sample_view_fraction(uint32_t value, uint32_t n, uint32_t d);

/** The viewport of a zoomed sample: `span` is `frames * 256 / zoom_q8`, at least `min(width, frames)` (one frame per column). `first` is centred on `focus` and clamped so that
 *  `[first, first + span)` lies inside `[0, frames)`.
 *  @param first receives the first frame
 *  @param span receives the number of frames */
void dk_sample_view_viewport(uint32_t frames, uint32_t focus, uint32_t zoom_q8, uint32_t width,
                             uint32_t *first, uint32_t *span);

/** The new first frame of a viewport after its span changes from `span_old` to `span_new` (both at most `frames`). The anchor frame keeps its screen fraction
 *  `(anchor - first_old) / span_old`; an anchor outside the old viewport uses 1/2. The result is clamped to `[0, frames - span_new]`; at `span_new >= frames` it is 0.
 *  It uses a 64-bit product and no 64-bit division. */
uint32_t dk_sample_view_zoom(uint32_t frames, uint32_t first_old, uint32_t span_old,
                             uint32_t span_new, uint32_t anchor);

/** The new first frame of the viewport `[first, first + span)` after the edited marker `frame` moved. A frame inside the view does not pan. Outside, the view pans just enough to put
 *  the frame `span / 8` from the edge it came from. The result is clamped to the sample. */
uint32_t dk_sample_view_follow(uint32_t frames, uint32_t first, uint32_t span, uint32_t frame);

/** Draws the waveform of the viewport `[first, first + span)` of a sample of `frames` frames, then the centre line and the START and END markers (frame positions). With `columns` set
 *  and `ncols` equal to the plot width, pixel x is `columns[x]`; otherwise each pixel comes from the overview bins. A marker inside `[first, first + span]` is a line with a flag (START's at
 *  the top, END's at the bottom); a marker outside the viewport is a solid 3 x 5 px arrow at that side of the plot, at the flag row, pointing outwards.
 *  With `prev` (a previous detail window of `pcols` columns over the frames `[pfirst, pfirst + pspan)`) and no exact columns, each pixel whose frame range lies inside it takes the min and
 *  max of the touched `prev` columns; other pixels use the overview.
 *  The vertical auto-scale takes the peak amplitude `amp` of the visible columns: `gain_q8 = amp == 0 ? 256 : min(vmax_q8, max(256, 32767 * 256 / amp))`. A `vmax_q8` of 256 turns it off,
 *  2048 allows up to 8x. It changes the display only. `vmax_q8` is limited to 8192.
 *  @param plot the plot rectangle; the call clips a copy and leaves this one as it was */
void dk_sample_view_draw_detail(const dk_canvas *c, const dk_sample_view_rect *plot,
                                uint32_t frames, uint32_t first, uint32_t span,
                                const dk_sample_peak *overview, unsigned bins,
                                const dk_sample_peak *columns, unsigned ncols,
                                const dk_sample_peak *prev, uint32_t pfirst, uint32_t pspan,
                                unsigned pcols, uint32_t start_frame, uint32_t end_frame,
                                unsigned vmax_q8);

/** As `dk_sample_view_draw_detail` without a previous window and without auto-scale. */
void dk_sample_view_draw(const dk_canvas *c, const dk_sample_view_rect *plot, uint32_t frames,
                         uint32_t first, uint32_t span, const dk_sample_peak *overview,
                         unsigned bins, const dk_sample_peak *columns, unsigned ncols,
                         uint32_t start_frame, uint32_t end_frame);

/** Draws the overview with the viewport following START (0..127 units). The zoom is Q8 with no fixed upper limit; the viewport keeps at least one frame per column. */
void dk_sample_view_rect_q8(const dk_canvas *c, const dk_sample_peak *peaks, uint32_t bins,
                            uint32_t frames, uint32_t start, uint32_t end, uint32_t zoom_q8,
                            const dk_sample_view_rect *plot);

/** Draws the portable direction and loop mark with canvas primitives only (no stock assets). The modes follow the sample PLAY convention: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD.
 *  @param x the left edge of the mark
 *  @param y the row of its middle line */
void dk_sample_view_play_glyph(const dk_canvas *c, int x, int y, unsigned mode);

#endif
