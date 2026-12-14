/* Checks the page widgets and the sub canvas: the frame a glyph widget picks and its clamps, the text of the zoom readout, and what a sub canvas lets through. The look is
   in the stories (sdk/stories); this is the logic behind it. */
#include <assert.h>
#include <string.h>
#include <dk/page/widgets.h>
#include <dk/sample/view.h>
#include <dk/ui/sub_canvas_c.h>

static unsigned char pixels[53][99];
static uint32_t last_frame;
static unsigned glyphs, blits;
static const uint32_t cols[25 * 3] = {0};
static dk_glyph value_glyph = {.w = 3,
                               .h = 3,
                               .kind = DK_GLYPH_KIND_VALUE,
                               .range = DK_GLYPH_RANGE_UNIPOLAR,
                               .frame_count = 25,
                               .frames = cols};

static void rect(int32_t a, int32_t b, int32_t c, int32_t d, int32_t color)
{
    assert(a >= 0 && b >= 0 && c < 99 && d < 53 && a <= c && b <= d);
    for (int y = b; y <= d; y++)
        for (int x = a; x <= c; x++)
            pixels[y][x] = color != 0;
}
static void glyph_call(const dk_glyph *g, uint32_t frame, int32_t x, int32_t y)
{
    (void)g;
    (void)x;
    (void)y;
    last_frame = frame;
    glyphs++;
}
static void blit_call(const uint32_t *columns, uint32_t w, uint32_t h, int32_t x, int32_t y)
{
    for (uint32_t c = 0; c < w; c++)
        for (uint32_t r = 0; r < h; r++)
            if (columns[c] & (0x80000000u >> r)) {
                assert(x + (int32_t)c >= 0 && x + (int32_t)c < 99 && y + (int32_t)r >= 0 &&
                       y + (int32_t)r < 53);
                pixels[y + (int32_t)r][x + (int32_t)c] = 1;
            }
    blits++;
}
static char last_text[16];
static void text_call(int32_t x, int32_t y, const char *s)
{
    (void)x;
    (void)y;
    strcpy(last_text, s);
}
static int32_t text_width_call(const char *s)
{
    return (int32_t)strlen(s) * 4;
}
static void text_in_call(int32_t x, int32_t y, dk_font f, const char *s)
{
    (void)f;
    text_call(x, y, s);
}
static int32_t text_width_in_call(dk_font f, const char *s)
{
    (void)f;
    return text_width_call(s);
}

int main(void)
{
    dk_canvas canvas = {.width = 99,
                        .height = 53,
                        .text = text_call,
                        .fill_rect = rect,
                        .text_width = text_width_call,
                        .text_in = text_in_call,
                        .text_width_in = text_width_in_call,
                        .blit = blit_call,
                        .glyph = glyph_call};
    /* encoder and level: 0..127, larger values clamp; tune: +/-192 eighths */
    dk_encoder_draw(&canvas, &value_glyph, 0, 0, 0);
    assert(last_frame == 0);
    dk_encoder_draw(&canvas, &value_glyph, 0, 0, 127);
    assert(last_frame == 24);
    dk_encoder_draw(&canvas, &value_glyph, 0, 0, 5000);
    assert(last_frame == 24);
    dk_level_draw(&canvas, &value_glyph, 0, 0, 64);
    assert(last_frame == 12);
    dk_tune_draw(&canvas, &value_glyph, 0, 0, -1000);
    assert(last_frame == 0);
    dk_tune_draw(&canvas, &value_glyph, 0, 0, 0);
    assert(last_frame == 12);
    glyphs = 0;
    dk_encoder_draw(&canvas, 0, 0, 0, 0);
    dk_encoder_draw(0, &value_glyph, 0, 0, 0);
    assert(glyphs == 0);
    /* the slot: the icon and the number; the zoom: the icon and "xN" */
    dk_slot_draw(&canvas, &value_glyph, 0, 0, 150, DK_SLOT_READY);
    assert(!strcmp(last_text, "99"));
    dk_slot_draw(&canvas, &value_glyph, 0, 0, 3, DK_SLOT_EMPTY);
    assert(!strcmp(last_text, "-"));
    dk_slot_draw(&canvas, &value_glyph, 0, 0, 3, DK_SLOT_LOADING);
    assert(!strcmp(last_text, "..."));
    {
        char z[6];
        dk_zoom_text(z, 256);
        assert(!strcmp(z, "x1.0"));
        dk_zoom_text(z, 395);
        assert(!strcmp(z, "x1.5"));
        dk_zoom_text(z, 9u * 256 + 200);
        assert(!strcmp(z, "x9.8"));
        dk_zoom_text(z, 10u * 256);
        assert(!strcmp(z, "x10"));
        dk_zoom_text(z, 512u * 256);
        assert(!strcmp(z, "x512"));
        dk_zoom_text(z, 10000u * 256);
        assert(!strcmp(z, "xMAX"));
    }
    /* a sub canvas translates and clips on all four edges */
    {
        dk_sub_canvas sub, inner;
        const dk_canvas *box = dk_sub_canvas_open(&sub, &canvas, 10, 10, 20, 10);
        assert(box->width == 20 && box->height == 10);
        memset(pixels, 0, sizeof pixels);
        box->fill_rect(-50, -50, 100, 100, 1);
        assert(pixels[10][10] && pixels[19][29] && !pixels[9][10] && !pixels[10][9] &&
               !pixels[20][29] && !pixels[19][30]);
        memset(pixels, 0, sizeof pixels);
        box->fill_rect(30, 0, 40, 5, 1); /* wholly outside */
        box->fill_rect(0, 30, 5, 40, 1);
        for (int y = 0; y < 53; y++)
            for (int x = 0; x < 99; x++)
                assert(!pixels[y][x]);
        box->frame_rect(-5, -5, 5, 5, 1); /* only the inside bars of the outline remain */
        assert(pixels[15][10] && pixels[10][15] && !pixels[9][15] && !pixels[15][9]);
        /* a glyph blit keeps the rows and columns inside */
        {
            static const uint32_t ones[4] = {0xffffffffu, 0xffffffffu, 0xffffffffu, 0xffffffffu};
            dk_glyph full = {.w = 4, .h = 32, .frame_count = 1, .frames = ones};
            memset(pixels, 0, sizeof pixels);
            box->glyph(&full, 0, -2, -3);
            assert(pixels[10][10] && pixels[10][11] && !pixels[10][12] && pixels[19][10] &&
                   !pixels[20][10]);
        }
        /* text is drawn by whole characters */
        last_text[0] = 0;
        box->text(-4, 2, "AB"); /* A (4 wide) is cut by the left edge: only B is drawn */
        assert(!strcmp(last_text, "B"));
        box->text(2, 2, "AB");
        assert(!strcmp(last_text, "AB"));
        last_text[0] = 0;
        box->text(2, -2, "AB"); /* cut by the top edge: nothing */
        assert(last_text[0] == 0);
        /* a box on a box clips to both and closing returns to the outer box */
        {
            const dk_canvas *in = dk_sub_canvas_open(&inner, box, 15, 5, 20, 20);
            memset(pixels, 0, sizeof pixels);
            in->fill_rect(0, 0, 19, 19, 1);
            assert(pixels[15][25] && pixels[19][29] && !pixels[20][25] && !pixels[15][30]);
            dk_sub_canvas_close(&inner);
            memset(pixels, 0, sizeof pixels);
            box->fill_rect(0, 0, 0, 0, 1);
            assert(pixels[10][10]);
        }
        dk_sub_canvas_close(&sub);
    }
    for (unsigned mode = 0; mode < 4; mode++) {
        dk_canvas fills = {.width = 99, .height = 53, .fill_rect = rect};
        memset(pixels, 0, sizeof pixels);
        dk_sample_view_play_glyph(&fills, 4, 8, mode);
        assert(pixels[5][7] == (mode < 2));
        assert(pixels[5][13] == (mode >= 2));
        assert(pixels[18][16] == (mode == 1 || mode == 2));
    }
    return 0;
}
