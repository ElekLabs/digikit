/* PROTOTYPE (lane/mappings-look, never merged): small pictures and text helpers that the catalogue entries share. */
#ifndef DK_LOOK_BASE_H
#define DK_LOOK_BASE_H
#include <dk/ui/ui.h>

/* ---- small pictures: one uint16 for each row, bit 15 the left column ---- */
static const uint16_t mk_cc[7] = {0x1000, 0x1000, 0xfe00, 0x8200, 0xfe00, 0x1000, 0x1000};
static const uint16_t mk_turn[7] = {0x7400, 0x8c00, 0x9c00, 0x9000, 0x8200, 0x4400, 0x3800};
static const uint16_t mk_tick[7] = {0x0000, 0x0200, 0x0600, 0x8c00, 0xd800, 0x7000, 0x2000};
static const uint16_t mk_warn[8] = {0x0800, 0x1c00, 0x1400, 0x3600, 0x3600, 0x7f00, 0x7700, 0xff80};

static void mk_put(const dk_canvas *c, int x, int y, const uint16_t *rows, int n)
{
    for (int r = 0; r < n; r++)
        for (int i = 0; i < 9; i++)
            if (rows[r] & (0x8000u >> i))
                c->fill_rect(c, x + i, y + r, x + i, y + r, 1);
}

static int mk_w(const dk_canvas *c, const char *s)
{
    return c->text_width(c, s);
}
static void mk_center(const dk_canvas *c, int cx, int y, const char *s)
{
    c->text(c, cx - mk_w(c, s) / 2, y, s);
}
static void mk_large_center(const dk_canvas *c, int cx, int y, const char *s)
{
    c->text_in(c, cx - c->text_width_in(c, DK_FONT_LARGE, s) / 2, y, DK_FONT_LARGE, s);
}

/* a triangle that points right; 4 wide, 7 high */
static void mk_arrow(const dk_canvas *c, int x, int y)
{
    for (int i = 0; i < 4; i++)
        c->fill_rect(c, x + i, y + i, x + i, y + 6 - i, 1);
}

static void mk_round_invert(const dk_canvas *c, int x0, int y0, int x1, int y1)
{
    c->invert_rect(c, x0, y0, x1, y1);
    /* the four corners go back */
    for (int i = 0; i < 4; i++) {
        int x = i & 1 ? x1 : x0, y = i & 2 ? y1 : y0;
        c->invert_rect(c, x, y, x, y);
    }
}

/* the only words of an empty list */
static void empty_text(const dk_canvas *c, const char *words)
{
    mk_large_center(c, 64, 22, words);
}

#endif
