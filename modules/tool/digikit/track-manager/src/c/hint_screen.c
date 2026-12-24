/* hint_screen: see hint_screen.h. */
#include "hint_screen.h"

#include <dk/ui/ui.h>

void hint_screen_draw(const dk_canvas *canvas, const hint_screen *screen)
{
    const dk_sub_canvas foot = dk_canvas_sub(canvas, 0, (int32_t)canvas->height - DK_STRIP_HINT_H,
                                             (int32_t)canvas->width, DK_STRIP_HINT_H);
    dk_hint_strip_draw(&foot.canvas, screen->line, 0);
}
