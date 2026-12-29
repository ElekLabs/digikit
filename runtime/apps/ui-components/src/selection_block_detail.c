/* core/ui-components: the opened row of a detail list (<dk/ui/components/selection_block.h>). Compiled into whoever uses it (sdk/src/ui) and by the host stories. */
#include <dk/ui/components/selection_block.h>

static dk_sub_canvas name_box(const dk_canvas *c)
{
    return dk_canvas_sub(c, DK_DETAIL_BLOCK_TEXT_X, DK_DETAIL_BLOCK_NAME_Y,
                         (int32_t)c->width - 2 * DK_DETAIL_BLOCK_TEXT_X, DK_DETAIL_BLOCK_NAME_H);
}

/* The top line: the left text or the caps of the chord, the signal square after it, and the right text at the right margin. */
static void top_line(const dk_canvas *c, const dk_selection_block_detail *d)
{
    int32_t width = 0;
    if (d->left) {
        c->text(c, DK_DETAIL_BLOCK_TEXT_X, DK_DETAIL_BLOCK_TOP_Y, d->left);
        width = c->text_width(c, d->left);
    } else if (d->chord.count) {
        dk_sub_canvas caps = dk_canvas_sub(
            c, DK_DETAIL_BLOCK_TEXT_X, DK_DETAIL_BLOCK_TOP_Y - DK_KEY_CAPS_SMALL_TEXT_Y,
            (int32_t)c->width - DK_DETAIL_BLOCK_TEXT_X, DK_KEY_CAPS_SMALL_H);
        width = dk_key_caps_draw(&caps.canvas, &d->chord, d->device, DK_KEY_CAPS_SMALL);
    }
    if (d->signal) {
        const int32_t x = DK_DETAIL_BLOCK_TEXT_X + width + DK_DETAIL_SIGNAL_GAP;
        const int32_t y = DK_DETAIL_BLOCK_TOP_Y + 1;
        c->fill_rect(c, x, y, x + DK_DETAIL_SIGNAL_SIZE - 1, y + DK_DETAIL_SIGNAL_SIZE - 1, 1);
    }
    if (d->right)
        c->text(c, (int32_t)c->width - DK_DETAIL_BLOCK_TEXT_X - c->text_width(c, d->right),
                DK_DETAIL_BLOCK_TOP_Y, d->right);
}

void dk_selection_block_detail_draw(const dk_canvas *c, const dk_selection_block_detail *detail,
                                    const char *name, const dk_scroll_text *scroll)
{
    dk_sub_canvas box;
    int32_t right, bottom;
    if (!c || !c->fill_rect || !c->invert_rect || !c->text || !c->text_width || !c->text_in ||
        c->width < 2 || c->height < 2)
        return;
    right = (int32_t)c->width - 1;
    bottom = (int32_t)c->height - 1;
    c->fill_rect(c, 0, 0, right, bottom, 0);
    if (detail)
        top_line(c, detail);
    box = name_box(c);
    dk_scroll_text_draw_in(&box.canvas, DK_FONT_LARGE, name, scroll);
    if (detail && detail->state)
        c->text(c, DK_DETAIL_BLOCK_TEXT_X, DK_DETAIL_BLOCK_STATE_Y, detail->state);
    c->invert_rect(c, 0, 0, right, bottom);
    /* round corners: the four corner pixels go back */
    c->invert_rect(c, 0, 0, 0, 0);
    c->invert_rect(c, right, 0, right, 0);
    c->invert_rect(c, 0, bottom, 0, bottom);
    c->invert_rect(c, right, bottom, right, bottom);
}

void dk_selection_block_detail_advance(const dk_canvas *c, const char *name, dk_scroll_text *state)
{
    dk_sub_canvas box;
    if (!c || !state)
        return;
    box = name_box(c);
    dk_scroll_text_advance_in(&box.canvas, DK_FONT_LARGE, name, state, 0);
}
