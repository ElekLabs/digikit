/* header_screen: draws a header line over the title rows of the page below it: an icon, the words at the left and the words at the right. It only draws; the view and
   the stories use it. */
#ifndef DK_SNAPSHOTS_HEADER_SCREEN_H
#define DK_SNAPSHOTS_HEADER_SCREEN_H
#include <dk/ui/ui.h>

#define HEADER_WORDS_BYTES 32
#define HEADER_RIGHT_BYTES 16

typedef struct header_line {
    const dk_glyph *icon; /* or 0 */
    char words[HEADER_WORDS_BYTES];
    char right[HEADER_RIGHT_BYTES];
} header_line;

void header_screen_draw(const dk_canvas *canvas, const header_line *line);

#endif
