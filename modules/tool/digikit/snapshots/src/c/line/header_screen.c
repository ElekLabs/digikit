/* header_screen: see header_screen.h. The plain title bar of the catalogue, with the words at the right in its trailing box. */
#include "header_screen.h"

void header_screen_draw(const dk_canvas *c, const header_line *line)
{
    const dk_title_bar_plain_style style = dk_title_bar_plain_style_over_page();
    const int32_t width = line->right[0] ? c->text_width(c, line->right) : 0;
    dk_sub_canvas right = dk_title_bar_plain_draw(c, line->icon, line->words, width, &style);
    if (width)
        right.canvas.text(&right.canvas, 0, 0, line->right);
}
