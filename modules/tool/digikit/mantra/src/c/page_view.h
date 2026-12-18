/* page_view: draws the device page of digikit/mantra from a model and the step mask, with the design system's components: the title bar, a row of knob cells, the page dots of the parameters and, below the knobs, one row of the 16 steps that the trig keys show.
 * It reads no settings and calls no service: what it shows is what it is given. */
#ifndef PAGE_VIEW_H
#define PAGE_VIEW_H
#include <dk/platform/canvas.h>

#include "page_model.h"

/* No cell is highlighted. */
#define PAGE_VIEW_NO_CELL PAGE_CELLS

/* Draws the page on `canvas`, the whole screen. `mask` is the steps that play (bit s of byte s / 8, GENERATOR_MASK_BYTES bytes). Cell `selected` shows its value in place of its label, inverted, as the stock
 * knob cells do. `knob` is the knob glyph of the cells, `toggle` the glyph of the on/off cell (a switch). */
void page_view_draw(const dk_canvas *canvas, const page_model *model, const uint8_t *mask,
                    uint32_t selected, const dk_glyph *knob, const dk_glyph *toggle);

#endif
