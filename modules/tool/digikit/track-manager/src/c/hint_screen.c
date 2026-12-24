/* hint_screen: see hint_screen.h. */
#include "hint_screen.h"

#include <dk/ui/ui.h>

#include "track_text.h"

void hint_screen_draw(const dk_canvas *canvas, const hint_screen *screen)
{
    char line[TRACK_TEXT_LINE_MAX];
    const dk_sub_canvas foot = dk_canvas_sub(canvas, 0, (int32_t)canvas->height - DK_STRIP_HINT_H,
                                             (int32_t)canvas->width, DK_STRIP_HINT_H);
    track_text_line(line, screen->track, screen->name);
    dk_hint_strip_draw(&foot.canvas, line, 0);
}
