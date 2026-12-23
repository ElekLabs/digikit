/* Sample page drawing that is not the waveform: the direction/loop mark of the PLAY cell. The waveform with its markers is the component <dk/ui/components/waveform.h>; the zoom and the
 * scroll of its view are dk_sample_viewport_* (<dk/ui/controls/sample_viewport.h>).
 *
 * The code lives once in the system package (runtime/apps/ui-components/src/sample_view.c); a module reaches it through the import declared below, and the host tests compile the same file. */
#ifndef DK_SAMPLE_VIEW_H
#define DK_SAMPLE_VIEW_H
#include <dk/platform/canvas.h>

/** Draws the portable direction and loop mark with canvas primitives only (no stock assets). The modes follow the sample PLAY convention: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD.
 *  @param x the left edge of the mark
 *  @param y the row of its middle line */
void dk_sample_view_play_glyph(const dk_canvas *c, int x, int y, unsigned mode);

#endif
