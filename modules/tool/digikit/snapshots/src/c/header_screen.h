/* header_screen: draws a header line over the title rows of the page below it. It only draws; the view and the stories use it. */
#ifndef DK_SNAPSHOTS_HEADER_SCREEN_H
#define DK_SNAPSHOTS_HEADER_SCREEN_H
#include <dk/ui/ui.h>

#include "header_line.h"

void header_screen_draw(const dk_canvas *canvas, const header_line *line);

#endif
