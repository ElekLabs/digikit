/* page_row.h. */
#include "page_row.h"

uint32_t dk_page_row(const dk_canvas *c, const char *text, uint32_t *pos, int32_t room)
{
    uint32_t start = *pos, len = 0, cut, brk = 0;
    int32_t used = 0;
    char one[2] = {0, 0};
    /* a width is the glyphs plus the font's spacing between neighbours, so a row summed character by character adds that spacing itself */
    const int32_t gap = c->text_width(c, "..") - 2 * c->text_width(c, ".");
    while (text[start + len] && len < DK_CANVAS_TEXT_MAX) {
        int32_t w;
        if (len > 0 && (text[start + len] == ' ' || text[start + len - 1] == '/'))
            brk = len;
        one[0] = text[start + len];
        w = c->text_width(c, one) + (len > 0 ? gap : 0);
        if (used + w > room && len > 0)
            break;
        used += w;
        len++;
    }
    cut = len;
    if (text[start + len] && brk > 0)
        cut = brk;
    *pos = start + cut;
    while (text[*pos] == ' ')
        (*pos)++;
    return cut;
}
