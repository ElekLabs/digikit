/* <dk/page/widgets.h>: the page widgets in one include: encoder, level, tune, sample slot and zoom readouts (<dk/ui/encoder.h>, level.h, tune.h, slot.h, zoom.h).
   Each draws one glyph of the module's set through `dk_canvas.glyph` (docs/design/design-system.md section 6); include the single header when only one is needed. */
#ifndef DK_WIDGETS_H
#define DK_WIDGETS_H
#include <dk/ui/encoder.h>
#include <dk/ui/level.h>
#include <dk/ui/slot.h>
#include <dk/ui/tune.h>
#include <dk/ui/zoom.h>
#endif
