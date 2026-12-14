/* Checks the decisions of the drawn components of <dk/ui/>: what is drawn at the limits (value bar, scroll bar, page dots, title bar, selection row) and the text the tune
   and slot readouts pick. The look is in the stories (sdk/stories); this is the logic behind it. */
#include <assert.h>
#include <string.h>
#include <dk/ui/components/hint_strip.h>
#include <dk/ui/components/page_dots.h>
#include <dk/ui/components/scrollbar.h>
#include <dk/ui/components/selection_row.h>
#include <dk/ui/widgets/slot.h>
#include <dk/ui/components/title_bar.h>
#include <dk/ui/widgets/tune.h>
#include <dk/ui/components/value_bar.h>

enum { W = 128, H = 64 };
static unsigned char pixels[H][W];
static char last_text[16];
static int32_t text_x, text_y, glyph_x;
static unsigned glyph_calls, text_calls, wide;

static void put(int32_t x, int32_t y, int v)
{
    assert(x >= 0 && y >= 0 && x < W && y < H);
    pixels[y][x] = (unsigned char)v;
}
static void fill(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d, int32_t color)
{
    (void)self;
    for (int32_t y = b; y <= d; y++)
        for (int32_t x = a; x <= c; x++)
            put(x, y, color != 0);
}
static void invert(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d)
{
    (void)self;
    for (int32_t y = b; y <= d; y++)
        for (int32_t x = a; x <= c; x++)
            put(x, y, !pixels[y][x]);
}
static void frame(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d, int32_t color)
{
    (void)self;
    fill(self, a, b, c, b, color);
    fill(self, a, d, c, d, color);
    fill(self, a, b, a, d, color);
    fill(self, c, b, c, d, color);
}
static void text(const dk_canvas *self, int32_t x, int32_t y, const char *s)
{
    (void)self;
    text_x = x;
    text_y = y;
    text_calls++;
    strcpy(last_text, s);
}
static int32_t text_width(const dk_canvas *self, const char *s)
{
    (void)self;
    return (int32_t)strlen(s) * (wide ? 10 : 4);
}
static void glyph(const dk_canvas *self, const dk_glyph *g, uint32_t f, int32_t x, int32_t y)
{
    (void)self;
    (void)g;
    (void)f;
    (void)y;
    glyph_x = x;
    glyph_calls++;
}

static unsigned lit(void)
{
    unsigned n = 0;
    for (int y = 0; y < H; y++)
        for (int x = 0; x < W; x++)
            n += pixels[y][x];
    return n;
}
static unsigned lit_in(int32_t a, int32_t b, int32_t c, int32_t d)
{
    unsigned n = 0;
    for (int32_t y = b; y <= d; y++)
        for (int32_t x = a; x <= c; x++)
            n += pixels[y][x];
    return n;
}

int main(void)
{
    static const uint32_t cols[17 * 3] = {0};
    dk_glyph g17 = {.w = 17, .h = 17, .frame_count = 3, .frames = cols};
    dk_glyph g9 = {.w = 9, .h = 9, .frame_count = 1, .frames = cols};
    dk_canvas c = {.width = W,
                   .height = H,
                   .text = text,
                   .fill_rect = fill,
                   .invert_rect = invert,
                   .frame_rect = frame,
                   .text_width = text_width,
                   .glyph = glyph};

    /* value bar: the inside fills in proportion, clamps, and has no fill for max 0; narrower than 3 draws nothing */
    memset(pixels, 0, sizeof pixels);
    dk_value_bar_draw(&c, 10, 10, 2, 5, 10);
    assert(lit() == 0);
    dk_value_bar_draw(&c, 10, 10, 22, 0, 10); /* inside 20 */
    assert(lit_in(11, 11, 30, 15) == 0 && pixels[10][10] && pixels[16][31]);
    dk_value_bar_draw(&c, 10, 10, 22, 5, 10);
    assert(lit_in(11, 11, 20, 15) == 50 && lit_in(21, 11, 30, 15) == 0);
    dk_value_bar_draw(&c, 10, 10, 22, 99, 10); /* clamps to full */
    assert(lit_in(11, 11, 30, 15) == 100);
    dk_value_bar_draw(&c, 10, 10, 22, 7, 0); /* max 0: the empty frame */
    assert(lit_in(11, 11, 30, 15) == 0 && pixels[10][10]);
    dk_value_bar_draw(&c, 10, 10, 22, 0xffffffffu, 0xffffffffu); /* no overflow */
    assert(lit_in(11, 11, 30, 15) == 100);

    /* scroll bar: nothing for h < 5 or when all rows are visible; the thumb is at least a row and clamps at the end */
    memset(pixels, 0, sizeof pixels);
    dk_scrollbar_draw(&c, 5, 5, 4, 0, 4, 12);
    dk_scrollbar_draw(&c, 5, 5, 44, 0, 12, 12);
    dk_scrollbar_draw(&c, 5, 5, 44, 0, 20, 12);
    assert(lit() == 0);
    dk_scrollbar_draw(&c, 5, 5, 44, 0, 4, 12); /* inside 42, thumb 14 at the top */
    assert(lit_in(6, 6, 6, 19) == 14 && pixels[20][6] == 0);
    dk_scrollbar_draw(&c, 5, 5, 44, 99, 4, 12); /* past the end: the thumb sits at the bottom */
    assert(pixels[47][6] && !pixels[33][6] && lit_in(6, 6, 6, 47) == 14);
    memset(pixels, 0, sizeof pixels);
    dk_scrollbar_draw(&c, 5, 5, 44, 1, 0, 1000000); /* visible 0: one row */
    assert(lit_in(6, 6, 6, 47) == 1);
    memset(pixels, 0, sizeof pixels);
    dk_scrollbar_draw(&c, 5, 5, 5, 3, 1, 4); /* h 5: inside 3, thumb 1 */
    assert(lit_in(6, 6, 6, 8) == 1);
    memset(pixels, 0, sizeof pixels);
    dk_scrollbar_draw(&c, 5, 5, 44, 0xffffffffu, 3, 0xffffffffu); /* no overflow */
    assert(lit_in(6, 6, 6, 47) >= 1);

    /* page dots: nothing for 0 and 1; a huge count draws a bounded column that fits the canvas */
    memset(pixels, 0, sizeof pixels);
    dk_page_dots_draw(&c, 60, 32, 0, 0);
    dk_page_dots_draw(&c, 60, 32, 0, 1);
    assert(lit() == 0);
    dk_page_dots_draw(&c, 60, 32, 1, 3); /* two single pixels and one 3x3 square */
    assert(lit() == 2 + 9);
    memset(pixels, 0, sizeof pixels);
    dk_page_dots_draw(&c, 60, 32, 2,
                      0xffffffffu); /* capped to H / 7 = 9 pages: 8 dots and one square */
    assert(lit() == 8 + 9);
    memset(pixels, 0, sizeof pixels);
    dk_page_dots_draw(&c, 60, 32, 50, 4); /* current past the end: no square */
    assert(lit() == 4);

    /* title bar: the bar is lit, the text cut out; no text still draws the bar; without invert_rect nothing */
    memset(pixels, 0, sizeof pixels);
    dk_title_bar_draw(&c, 3, 0);
    assert(lit_in(0, 3, W - 1, 3 + DK_STRIP_TITLE_H - 1) == W * DK_STRIP_TITLE_H &&
           lit_in(0, 3 + DK_STRIP_TITLE_H, W - 1, 20) == 0);
    memset(pixels, 0, sizeof pixels);
    {
        dk_canvas bare = c;
        bare.invert_rect = 0;
        dk_title_bar_draw(&bare, 0, "X");
        assert(lit() == 0);
    }

    /* selection row: the text starts after the icon; without a glyph call the icon is left out and the text starts at the plain position */
    text_calls = glyph_calls = 0;
    dk_selection_row_draw(&c, &g9, 10, 10, 50, "AB", 0);
    assert(glyph_calls == 1 && text_x == 22 && text_y == 13 && !strcmp(last_text, "AB"));
    dk_selection_row_draw(&c, 0, 10, 10, 50, "AB", 0);
    assert(glyph_calls == 1 && text_x == 13);
    {
        dk_canvas bare = c;
        bare.glyph = 0;
        dk_selection_row_draw(&bare, &g9, 10, 10, 50, "CD", 1);
        assert(glyph_calls == 1 && text_x == 13 && !strcmp(last_text, "CD"));
    }
    memset(pixels, 0, sizeof pixels);
    dk_selection_row_draw(&c, 0, 10, 10, 50, 0,
                          1); /* selected, no text: the row is inverted whole */
    assert(lit_in(10, 10, 59, 20) == 50 * 11);

    /* tune: the ring only, no text; a NULL glyph draws nothing */
    text_calls = 0;
    dk_tune_draw(&c, &g17, 0, 0, -20);
    dk_tune_draw(&c, 0, 0, 0, 5);
    assert(text_calls == 0);

    /* slot: content wider than its box starts at the left edge instead of before it */
    wide = 1;
    glyph_calls = 0;
    dk_slot_draw(&c, &g9, 30, 5, 99, DK_SLOT_READY); /* 9 + 2 + 20 = 31 > 22 */
    assert(glyph_calls == 1 && glyph_x == 30);
    wide = 0;
    dk_slot_draw(&c, &g9, 30, 5, 99, DK_SLOT_READY);
    assert(glyph_x > 30);
    dk_slot_draw(&c, 0, 30, 5, 9, DK_SLOT_READY);
    assert(glyph_calls == 2);

    /* hint strip: text wider than the canvas starts at x 0 */
    wide = 1;
    dk_hint_strip_draw(&c, "AAAAAAAAAAAAAA");
    assert(text_x == 0);
    wide = 0;
    return 0;
}
