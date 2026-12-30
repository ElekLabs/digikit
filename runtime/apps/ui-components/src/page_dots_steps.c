/* core/ui-components: the step squares (<dk/ui/components/page_dots.h>). Compiled into whoever uses them (sdk/src/ui) and by the host stories. */
#include <dk/ui/components/page_dots.h>

void dk_page_dots_steps_draw(const dk_canvas *c, uint32_t current, uint32_t count,
                             const dk_page_dots_style *style)
{
    const dk_page_dots_style stock = dk_page_dots_style_steps();
    if (!style)
        style = &stock;
    if (!c || !c->fill_rect || !c->frame_rect || style->pitch < 1)
        return;
    /* only the squares that start inside the box */
    for (uint32_t i = 0; i < count && i < c->width; i++) {
        const int32_t x = (int32_t)i * style->pitch, last = style->width - 1;
        if (i <= current)
            c->fill_rect(c, x, 0, x + last, last, 1);
        else
            c->frame_rect(c, x, 0, x + last, last, 1);
    }
}
