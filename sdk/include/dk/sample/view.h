/**
 * @file dk/sample/view.h
 *
 * The play mark is the small drawing that shows the play direction and loop of a sample.
 *
 * Use it on a sample page that you draw. Give `dk_sample_view_play_glyph` the canvas, the position and the play mode.
 * The waveform is in <dk/ui/components/waveform.h>, and its zoom and scroll are in <dk/ui/controls/sample_viewport.h>.
 */
#ifndef DK_SAMPLE_VIEW_H
#define DK_SAMPLE_VIEW_H
/* For maintainers: the code is in the system package (runtime/apps/ui-components/src/sample_view.c), and the host tests compile the same file. */
#include <dk/platform/canvas.h>

/**
 * Draws the play mark: an arrow that shows the direction, and a loop below it for the loop modes. It is 13 pixels wide.
 * @param c the canvas; it must have a `fill_rect` call
 * @param x the left column of the mark
 * @param y the row of the middle line of the arrow; the mark uses the rows `y - 3` to `y + 11`
 * @param mode 0 REV, 1 REV.L (loop), 2 FWD.L (loop), 3 FWD
 */
void dk_sample_view_play_glyph(const dk_canvas *c, int x, int y, unsigned mode);

#endif
