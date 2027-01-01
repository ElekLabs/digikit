/* morph_screen: see morph_screen.h. */
#include "morph_screen.h"

#include <dk/core/text.h>
#include <dk/ui/components/value_bar.h>

#define WIDTH 128
#define MARGIN 4

static void centred(const dk_canvas *c, int32_t y, const char *words)
{
    c->text(c, (WIDTH - c->text_width(c, words)) / 2, y, words);
}

static void right(const dk_canvas *c, int32_t y, const char *words)
{
    c->text(c, WIDTH - MARGIN - c->text_width(c, words), y, words);
}

/* "A: 1" and "5 KNOBS" of one end, `x_right` for the right side. */
static void end(const dk_canvas *c, char letter, uint8_t slot, uint8_t knobs, int x_right)
{
    char name[16] = {letter, ':', ' ', '-', 0}, count[16];
    if (slot)
        dk_text_utoa(name + 3, slot);
    uint32_t n = 0;
    count[0] = 0;
    if (slot) {
        char number[12];
        dk_text_utoa(number, knobs);
        n = dk_text_append(count, sizeof count, n, number);
        dk_text_append(count, sizeof count, n, knobs == 1 ? " KNOB" : " KNOBS");
    }
    if (x_right) {
        right(c, 11, name);
        right(c, 19, count);
    } else {
        c->text(c, MARGIN, 11, name);
        c->text(c, MARGIN, 19, count);
    }
}

void morph_screen_draw(const dk_canvas *c, const morph_screen *screen)
{
    dk_sub_canvas strip = dk_canvas_sub(c, 0, 0, WIDTH, DK_STRIP_TITLE_H);
    dk_sub_canvas bar = dk_canvas_sub(c, MARGIN, 28, WIDTH - 2 * MARGIN, 11);
    c->fill_rect(c, 0, 0, WIDTH - 1, 63, 0);
    dk_title_bar_draw(&strip.canvas, "MORPH", 0);
    end(c, 'A', screen->a, screen->knobs_a, 0);
    end(c, 'B', screen->b, screen->knobs_b, 1);
    dk_value_bar_draw(&bar.canvas, screen->position < 0 ? 0 : (uint32_t)screen->position, 127, 0);
    centred(c, 43, screen->value);
    centred(c, 56, screen->hint);
}
