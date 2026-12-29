/* core/ui-components: the plain title bar (<dk/ui/components/title_bar.h>). Compiled into whoever uses it (sdk/src/ui) and by the host stories. */
#include <dk/ui/components/title_bar.h>

dk_sub_canvas dk_title_bar_plain_draw(const dk_canvas *c, const dk_glyph *icon, const char *text,
                                      int32_t trailing_w, const dk_title_bar_plain_style *style)
{
    const dk_title_bar_plain_style stock = dk_title_bar_plain_style_stock();
    int32_t width, x, end;
    if (!style)
        style = &stock;
    if (!c || !c->fill_rect || !c->text)
        return dk_canvas_sub(c, 0, 0, 0, 0);
    width = (int32_t)c->width;
    x = style->text_x;
    c->fill_rect(c, 0, 0, width - 1, style->height - 1, 0);
    if (icon && c->glyph) {
        c->glyph(c, icon, 0, x, style->icon_y);
        x += icon->w + style->icon_gap;
    }
    end = trailing_w > 0 ? width - style->trailing_end - trailing_w : width;
    if (text) {
        dk_sub_canvas words = dk_canvas_sub(
            c, x, 0, end - x - (trailing_w > 0 ? DK_STRIP_PLAIN_TRAILING_GAP : 0), style->height);
        words.canvas.text(&words.canvas, 0, style->text_y, text);
    }
    if (style->rule_step > 0)
        for (int32_t at = 0; at < width; at += style->rule_step)
            c->fill_rect(c, at, style->height - 1, at, style->height - 1, 1);
    return dk_canvas_sub(c, end, style->trailing_y, trailing_w > 0 ? trailing_w : 0,
                         style->height - style->trailing_y);
}
