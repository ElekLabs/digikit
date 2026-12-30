/* core/ui-components: the empty page (<dk/ui/components/empty_page.h>). Compiled into whoever uses it (sdk/src/ui) and by the host stories. */
#include <dk/ui/components/empty_page.h>

void dk_empty_page_hint_draw(const dk_canvas *c, const char *word)
{
    const int32_t x = DK_EMPTY_PAGE_ARROW_X;
    if (!c || !c->fill_rect || !c->text || !word)
        return;
    for (int32_t i = 0; i < DK_EMPTY_PAGE_ARROW_W; i++)
        c->fill_rect(c, x + i, i, x + i, DK_EMPTY_PAGE_HINT_H - 1 - i, 1);
    c->text(c, x + DK_EMPTY_PAGE_ARROW_W + DK_EMPTY_PAGE_ARROW_GAP, 0, word);
}

void dk_empty_page_draw(const dk_canvas *c, const dk_glyph *picture, const char *words,
                        const char *hint)
{
    int32_t width, y;
    if (!c || !c->fill_rect || !c->text || !c->text_in || !c->text_width_in)
        return;
    width = (int32_t)c->width;
    c->fill_rect(c, 0, 0, width - 1, (int32_t)c->height - 1, 0);
    y = picture ? DK_EMPTY_PAGE_PICTURE_WORDS_Y : DK_EMPTY_PAGE_WORDS_Y;
    if (picture && c->glyph)
        c->glyph(c, picture, 0, (width - picture->w) / 2,
                 (DK_EMPTY_PAGE_PICTURE_WORDS_Y - picture->h) / 2);
    if (words)
        c->text_in(c, width / 2 - c->text_width_in(c, DK_FONT_LARGE, words) / 2, y, DK_FONT_LARGE,
                   words);
    if (hint) {
        dk_sub_canvas line = dk_canvas_sub(c, 0, DK_EMPTY_PAGE_HINT_Y, width, DK_EMPTY_PAGE_HINT_H);
        dk_empty_page_hint_draw(&line.canvas, hint);
    }
}
