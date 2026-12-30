/* Checks the decisions of the drawn components of <dk/ui/>: what is drawn at the limits (value bar, scroll bar, page dots, title bar, selection row) and the text the tune
   and slot readouts pick. The look is in the stories (sdk/stories); this is the logic behind it. */
#include <assert.h>
#include <string.h>
#include <dk/ui/components/hint_strip.h>
#include <dk/ui/components/page_dots.h>
#include <dk/ui/components/route.h>
#include <dk/ui/components/scrollbar.h>
#include <dk/ui/components/search_bar.h>
#include <dk/ui/components/selection_row.h>
#include <dk/ui/components/side_panel.h>
#include <dk/ui/widgets/slot.h>
#include <dk/ui/components/title_bar.h>
#include <dk/ui/widgets/tune.h>
#include <dk/ui/components/value_bar.h>

/* the block clock the components read: no time passes in this test */
uint32_t dk_time_blocks(void)
{
    return 0;
}

enum { W = 128, H = 64 };
static unsigned char pixels[H][W];
static char last_text[48];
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

/* a box draws text through its parent's `text_in` and measures with `text_width_in` and `text_height_in` */
static void text_in(const dk_canvas *self, int32_t x, int32_t y, dk_font font, const char *s)
{
    (void)font;
    text(self, x, y, s);
}
static int32_t text_width_in(const dk_canvas *self, dk_font font, const char *s)
{
    (void)font;
    return text_width(self, s);
}
static int32_t text_height_in(const dk_canvas *self, dk_font font)
{
    (void)self;
    (void)font;
    return 6;
}
/* a box draws a glyph through its parent's `blit`: it counts like a glyph call */
static void blit(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h, int32_t x,
                 int32_t y)
{
    (void)self;
    (void)columns;
    (void)w;
    (void)h;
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

static dk_sub_canvas the_box;
/* the box (x, y, w, h) of `parent`, valid until the next call */
static const dk_canvas *box(const dk_canvas *parent, int32_t x, int32_t y, int32_t w, int32_t h)
{
    the_box = dk_canvas_sub(parent, x, y, w, h);
    return &the_box.canvas;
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
                   .glyph = glyph,
                   .blit = blit,
                   .text_in = text_in,
                   .text_width_in = text_width_in,
                   .text_height_in = text_height_in};

    /* value bar: the inside fills in proportion, clamps, and has no fill for max 0; narrower than 3 draws nothing */
    memset(pixels, 0, sizeof pixels);
    dk_value_bar_draw(box(&c, 10, 10, 2, DK_VALUE_BAR_HEIGHT), 5, 10, 0);
    assert(lit() == 0);
    dk_value_bar_draw(box(&c, 10, 10, 22, DK_VALUE_BAR_HEIGHT), 0, 10, 0); /* inside 20 */
    assert(lit_in(11, 11, 30, 15) == 0 && pixels[10][10] && pixels[16][31]);
    dk_value_bar_draw(box(&c, 10, 10, 22, DK_VALUE_BAR_HEIGHT), 5, 10, 0);
    assert(lit_in(11, 11, 20, 15) == 50 && lit_in(21, 11, 30, 15) == 0);
    dk_value_bar_draw(box(&c, 10, 10, 22, DK_VALUE_BAR_HEIGHT), 99, 10, 0); /* clamps to full */
    assert(lit_in(11, 11, 30, 15) == 100);
    dk_value_bar_draw(box(&c, 10, 10, 22, DK_VALUE_BAR_HEIGHT), 7, 0,
                      0); /* max 0: the empty frame */
    assert(lit_in(11, 11, 30, 15) == 0 && pixels[10][10]);
    dk_value_bar_draw(box(&c, 10, 10, 22, DK_VALUE_BAR_HEIGHT), 0xffffffffu, 0xffffffffu,
                      0); /* no overflow */
    assert(lit_in(11, 11, 30, 15) == 100);

    /* scroll bar: nothing under 3 rows or when all rows are visible; the thumb size and place round half up with no minimum and clamp at the end; the track is dithered */
    memset(pixels, 0, sizeof pixels);
    dk_scrollbar_draw(box(&c, 5, 5, DK_LIST_SCROLL_W, DK_LIST_SCROLL_MIN_H - 1), 0, 4, 12, 0);
    dk_scrollbar_draw(box(&c, 5, 5, DK_LIST_SCROLL_W, 44), 0, 12, 12, 0);
    dk_scrollbar_draw(box(&c, 5, 5, DK_LIST_SCROLL_W, 44), 0, 20, 12, 0);
    assert(lit() == 0);
    /* the preset browser's bar of a list that fits (finding 210 section 5): as many rows as shown draws the whole outline, fewer a thumb that runs off the bottom, so no bottom edge */
    dk_scrollbar_style browser_bar = dk_scrollbar_style_stock();
    browser_bar.when_fits = 1;
    dk_scrollbar_draw(box(&c, 5, 5, DK_LIST_SCROLL_W, 44), 0, 8, 8, &browser_bar);
    assert(lit_in(5, 48, 9, 48) == 5 && lit_in(5, 5, 9, 5) == 5 && lit_in(6, 6, 8, 47) == 0);
    assert(lit() == 2 * 5 + 2 * 42);
    memset(pixels, 0, sizeof pixels);
    dk_scrollbar_draw(box(&c, 5, 5, DK_LIST_SCROLL_W, 44), 0, 8, 7, &browser_bar);
    assert(lit_in(6, 48, 8, 48) == 0 && pixels[48][5] && pixels[48][9]);
    assert(lit() == 5 + 2 * 43);
    memset(pixels, 0, sizeof pixels);
    dk_scrollbar_draw(box(&c, 5, 5, DK_LIST_SCROLL_W, DK_LIST_SCROLL_MIN_H), 0, 1, 4, 0);
    assert(lit() > 0);
    memset(pixels, 0, sizeof pixels);
    dk_scrollbar_draw(
        box(&c, 5, 5, DK_LIST_SCROLL_W, 44), 0, 4, 12,
        0); /* 44 * 4 / 12 = 14.67: the thumb is 15 rows, outlined, its inside clear */
    assert(lit_in(5, 5, 9, 5) == 5 && lit_in(5, 19, 9, 19) == 5 && lit_in(6, 6, 8, 18) == 0 &&
           !pixels[19][4]);
    assert(pixels[26][6] && !pixels[27][6] && !pixels[26][7] &&
           pixels[27][7]); /* the track: a checkerboard, flipped for each column */
    memset(pixels, 0, sizeof pixels);
    dk_scrollbar_draw(box(&c, 5, 5, DK_LIST_SCROLL_W, 44), 99, 4, 12,
                      0); /* past the end: the thumb sits at the bottom (rows 29..43) */
    assert(pixels[34][5] && !pixels[33][5] && lit_in(5, 48, 9, 48) == 5);
    memset(pixels, 0, sizeof pixels);
    dk_scrollbar_draw(box(&c, 5, 5, DK_LIST_SCROLL_W, 44), 1, 0, 1000000,
                      0); /* a thumb that rounds to 0 rows draws 2 */
    assert(lit_in(5, 5, 9, 6) == 10);
    memset(pixels, 0, sizeof pixels);
    dk_scrollbar_draw(box(&c, 5, 5, DK_LIST_SCROLL_W, 44), 0xffffffffu, 3, 0xffffffffu,
                      0); /* no overflow */
    assert(lit() > 0);

    /* page dots: nothing for 0 and 1; a huge count draws a bounded column that fits the canvas */
    memset(pixels, 0, sizeof pixels);
    dk_page_dots_draw(box(&c, 60, 0, DK_PAGE_DOTS_WIDTH, 2 * 32), 0, 0, 0);
    dk_page_dots_draw(box(&c, 60, 0, DK_PAGE_DOTS_WIDTH, 2 * 32), 0, 1, 0);
    assert(lit() == 0);
    dk_page_dots_draw(box(&c, 60, 0, DK_PAGE_DOTS_WIDTH, 2 * 32), 1, 3,
                      0); /* two single pixels and one 3x3 square */
    assert(lit() == 2 + 9);
    memset(pixels, 0, sizeof pixels);
    dk_page_dots_draw(box(&c, 60, 0, DK_PAGE_DOTS_WIDTH, 2 * 32), 2, 0xffffffffu,
                      0); /* capped to H / 7 = 9 pages: 8 dots and one square */
    assert(lit() == 8 + 9);
    memset(pixels, 0, sizeof pixels);
    dk_page_dots_draw(box(&c, 60, 0, DK_PAGE_DOTS_WIDTH, 2 * 32), 50, 4,
                      0); /* current past the end: no square */
    assert(lit() == 4);

    /* title bar: the bar is lit, the text cut out; no text still draws the bar; without invert_rect nothing */
    memset(pixels, 0, sizeof pixels);
    dk_title_bar_draw(box(&c, 0, 3, W, DK_STRIP_TITLE_H), 0, 0);
    assert(lit_in(0, 3, W - 1, 3 + DK_STRIP_TITLE_BAR_H - 1) ==
               W * DK_STRIP_TITLE_BAR_H - 4 &&                   /* the four corners stay dark */
           lit_in(0, 3 + DK_STRIP_TITLE_BAR_H, W - 1, 20) == 0); /* the separator row is empty */
    /* a title wider than 120 px becomes ".." and the last n - 2 characters, n = the characters of its start that fit (30 at 4 px) */
    memset(pixels, 0, sizeof pixels);
    dk_title_bar_draw(box(&c, 0, 0, W, DK_STRIP_TITLE_H),
                      "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcd", 0);
    assert(!strcmp(last_text, "..CDEFGHIJKLMNOPQRSTUVWXYZabcd") && strlen(last_text) == 30);
    memset(pixels, 0, sizeof pixels);
    {
        dk_canvas bare = c;
        bare.invert_rect = 0;
        dk_title_bar_draw(&bare, "X", 0);
        assert(lit() == 0);
    }

    /* selection row: the text starts after the icon; without a glyph call the icon is left out and the text starts at the plain position */
    text_calls = glyph_calls = 0;
    dk_selection_row_draw(box(&c, 10, 10, 50, DK_LIST_SETTINGS_BAR_H), &g9, "AB", 0, 0);
    assert(glyph_calls == 1 && text_x == 22 && text_y == 12 && !strcmp(last_text, "AB"));
    dk_selection_row_draw(box(&c, 10, 10, 50, DK_LIST_SETTINGS_BAR_H), 0, "AB", 0, 0);
    assert(glyph_calls == 1 && text_x == 13);
    {
        dk_canvas bare = c;
        bare.glyph = 0;
        dk_selection_row_draw(&bare, &g9, "CD", 1, 0);
        assert(glyph_calls == 1 && text_x == 3 && !strcmp(last_text, "CD"));
    }
    memset(pixels, 0, sizeof pixels);
    dk_selection_row_draw(
        box(&c, 10, 10, 50, DK_LIST_SETTINGS_BAR_H), 0, 0, 1,
        0); /* selected, no text: the row is inverted whole but for its four corners */
    assert(lit_in(10, 10, 59, 20) == 50 * 11 - 4);

    /* tune: the ring only, no text; a NULL glyph draws nothing */
    text_calls = 0;
    dk_tune_draw(&c, DK_PLACE_CENTER, &g17, -20);
    dk_tune_draw(&c, DK_PLACE_CENTER, 0, 5);
    assert(text_calls == 0);

    /* slot: content wider than its box starts at the left edge instead of before it */
    wide = 1;
    glyph_calls = 0;
    dk_slot_draw(box(&c, 30, 5, DK_SLOT_WIDTH, DK_SLOT_HEIGHT), DK_PLACE_CENTER, &g9, 99,
                 DK_SLOT_READY, 0); /* 9 + 2 + 20 = 31 > 22 */
    assert(glyph_calls == 1 && glyph_x == 30);
    wide = 0;
    dk_slot_draw(box(&c, 30, 5, DK_SLOT_WIDTH, DK_SLOT_HEIGHT), DK_PLACE_CENTER, &g9, 99,
                 DK_SLOT_READY, 0);
    assert(glyph_x > 30);
    dk_slot_draw(box(&c, 30, 5, DK_SLOT_WIDTH, DK_SLOT_HEIGHT), DK_PLACE_CENTER, 0, 9,
                 DK_SLOT_READY, 0);
    assert(glyph_calls == 2);

    /* hint strip: text wider than the canvas starts at x 0 */
    wide = 1;
    dk_hint_strip_draw(&c, "AAAAAAAAAAAAAA", 0);
    assert(text_x == 0);
    wide = 0;

    /* side panel: a first row past the last page clamps to it (the last item is drawn); a text is cut by whole characters to the row less 2 columns (38 - 2 = 36 px = 9 characters at 4 px) */
    {
        static const char *const items[12] = {"A", "B", "C", "D", "E", "F",
                                              "G", "H", "I", "J", "K", "L"};
        static const uint8_t ticks[12] = {1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0};
        dk_side_panel_view v = {DK_PANEL_SIDE_LEFT, 1, items, 12, 0, 99, 11};
        memset(pixels, 0, sizeof pixels);
        dk_side_panel_draw(&c, &v, 0);
        assert(!strcmp(last_text, "L"));
        v.first = 0;
        v.checked = ticks;
        glyph_calls = 0;
        dk_side_panel_draw(&c, &v, 0); /* rows 0..7 are visible: three of them are checked */
        assert(glyph_calls == 3);
        {
            char fit[33];
            dk_text_fit(&c, fit, dk_text_fit_append(fit, 0, 32, "ABCDEFGHIJKLMNOP", 32), 36);
            assert(!strcmp(fit, "ABCDEFGHI"));
            dk_text_fit(&c, fit, dk_text_fit_append(fit, 0, 32, "ABC", 32), 0);
            assert(fit[0] == 0);
        }
    }
    /* route: a tag for each allowed route, the active one inverted; a route that is not allowed has no tag, and an active route that is not allowed inverts nothing */
    memset(pixels, 0, sizeof pixels);
    text_calls = 0;
    dk_route_draw(box(&c, 0, 0, 60, 20), 0, DK_ROUTE_MASTER, 0);
    assert(text_calls == 0);
    dk_route_draw(box(&c, 0, 0, 60, 20), DK_ROUTE_SEND, DK_ROUTE_SEND, 0);
    assert(text_calls == 1 && !strcmp(last_text, "SEND"));
    text_calls = 0;
    dk_route_draw(box(&c, 0, 0, 60, 20), DK_ROUTE_MASTER | DK_ROUTE_SEND, DK_ROUTE_MASTER, 0);
    assert(text_calls == 2 && !strcmp(last_text, "SEND"));
    memset(pixels, 0, sizeof pixels);
    dk_route_draw(box(&c, 0, 0, 60, 20), DK_ROUTE_MASTER, DK_ROUTE_SEND, 0);
    assert(lit_in(0, 0, 59, 19) ==
           2 * 28 + 2 * 5); /* 28 x 7: only the outline of the tag is lit, no bar */

    /* search bar: the value is cut at 12 characters; the filter style cuts at 16 and has no hint */
    {
        dk_search_bar_style s = dk_search_bar_style_stock();
        s.hint = 0;
        dk_search_bar_draw(box(&c, 0, 55, W, DK_SEARCH_BAR_H), "ABCDEFGHIJKLMNOP", &s);
        assert(!strcmp(last_text, "SEARCH: \"ABCDEFGHIJKL\""));
        s = dk_search_bar_style_filter();
        dk_search_bar_draw(box(&c, 0, 55, W, DK_SEARCH_BAR_H), "ABCDEFGHIJKLMNOPQRST", &s);
        assert(!strcmp(last_text, "FILTER: ABCDEFGHIJKLMNOP"));
    }
    return 0;
}
