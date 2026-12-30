/* core/ui-components: the title bar (<dk/ui/components/title_bar.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include "ui_components.h"
#include <dk/ui/components/title_bar.h>

void dk_title_bar_draw(const dk_canvas *c, const char *text, const dk_title_bar_style *style)
{
    dk_title_bar_style stock;
    char head[DK_TITLE_BAR_TEXT_MAX + 1];
    int32_t last;
    if (!c || !c->fill_rect || !c->invert_rect || !c->text)
        return;
    stock = dk_title_bar_style_stock();
    if (style && !dk_ui_style_load(&stock, sizeof stock, style, DK_TITLE_BAR_STYLE_SIZE_V1,
                                   "title_bar_style"))
        return;
    style = &stock;
    last = style->height - 1;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, last, 0);
    if (text && style->shorten_px > 0 && c->text_width &&
        c->text_width(c, text) > style->shorten_px) {
        /* n characters of the start fit: the title is ".." and the last n - 2 characters */
        uint32_t len = 0, fit, from;
        len = dk_text_fit_append(head, 0, DK_TITLE_BAR_TEXT_MAX, text, DK_TITLE_BAR_TEXT_MAX);
        fit = dk_text_fit(c, head, len, style->shorten_px);
        if (text[len] == 0 && fit >= 2 && fit < len) {
            from = len - (fit - 2);
            head[0] = '.';
            head[1] = '.';
            for (uint32_t i = 2; i < fit; i++)
                head[i] = text[from + i - 2];
            head[fit] = 0;
            dk_text_left_out(text, fit - 2);
            text = head;
        }
    }
    if (text) {
        int32_t left = style->text_x;
        if (style->centred && c->text_width) {
            left =
                (int32_t)c->width / 2 -
                c->text_width(c, text) /
                    2; /* the stock centre: x - width / 2, the half cut down (finding 203 section 1) */
            left = left < style->text_x ? style->text_x : left;
        }
        c->text(c, left, style->text_y, text);
    }
    c->invert_rect(c, 0, 0, (int32_t)c->width - 1, last);
    if (style->round && c->width >= 2 && last >= 1) {
        const int32_t right = (int32_t)c->width - 1;
        c->fill_rect(c, 0, 0, 0, 0, 0);
        c->fill_rect(c, right, 0, right, 0, 0);
        c->fill_rect(c, 0, last, 0, last, 0);
        c->fill_rect(c, right, last, right, last, 0);
    }
}
