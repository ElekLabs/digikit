/**
 * @file dk/ui/widgets/crossfade.h
 * PROTOTYPE (lane/xfade-look, never merged). The two pieces of a loop crossfade on a waveform.
 */
#ifndef DK_UI_WIDGETS_CROSSFADE_H
#define DK_UI_WIDGETS_CROSSFADE_H
#include <dk/platform/canvas.h>
#include <dk/sample/frame_window.h>

/** The two pieces, in frames; each is `first` to `end` (not included). An empty piece draws nothing. */
typedef struct dk_crossfade_view {
    dk_frame_window window;      /**< the visible frames and the columns of the plot */
    uint32_t in_first, in_end;   /**< the piece that fades in */
    uint32_t out_first, out_end; /**< the piece that fades out */
    int32_t reverse;             /**< 1: the pieces play backwards */
    int32_t weak; /**< taper, result: what is not heard is 0 a dither, 1 an outline */
    int32_t look; /**< 0 ramps, 1 shade, 2 wedges, 3 taper, 4 result, 5 ghost (prototype only) */
} dk_crossfade_view;

/** Draws over the peaks, before the markers: looks 0 and 1. */
void dk_crossfade_draw(const dk_canvas *c, const dk_crossfade_view *view);
/** Draws after the markers, on the last row of the plot: the dotted rail of look 2. */
void dk_crossfade_rail_draw(const dk_canvas *c, const dk_crossfade_view *view);
/** Draws the wedges of look 2 in a box of a few rows above the plot. */
void dk_crossfade_wedges_draw(const dk_canvas *c, const dk_crossfade_view *view);
#endif
