/* Checks the page widgets and the sub canvas: the frame a glyph widget picks and its clamps, the text of the zoom readout, and what a sub canvas lets through. The look is
   in the stories (sdk/stories); this is the logic behind it. */
#include <assert.h>
#include <string.h>
#include <dk/ui/ui.h>
#include <dk/sample/view.h>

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

static void rect(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d, int32_t color)
{
    (void)self;
    assert(a >= 0 && b >= 0 && c < 99 && d < 53 && a <= c && b <= d);
    for (int y = b; y <= d; y++)
        for (int x = a; x <= c; x++)
            pixels[y][x] = color != 0;
}
static void flip_call(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d)
{
    (void)self;
    assert(a >= 0 && b >= 0 && c < 99 && d < 53 && a <= c && b <= d);
    for (int y = b; y <= d; y++)
        for (int x = a; x <= c; x++)
            pixels[y][x] ^= 1;
}
/* the trig hint sits on the bottom rows of a screen, below this file's canvas: only its text is read */
static void no_rect(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d,
                    int32_t color)
{
    (void)self;
    (void)a;
    (void)b;
    (void)c;
    (void)d;
    (void)color;
}
static void glyph_call(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x,
                       int32_t y)
{
    (void)self;
    (void)g;
    (void)x;
    (void)y;
    last_frame = frame;
    glyphs++;
}
static void blit_call(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h,
                      int32_t x, int32_t y)
{
    (void)self;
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
static void text_call(const dk_canvas *self, int32_t x, int32_t y, const char *s)
{
    (void)self;
    (void)x;
    (void)y;
    strcpy(last_text, s);
}
static int32_t text_width_call(const dk_canvas *self, const char *s)
{
    (void)self;
    return (int32_t)strlen(s) * 4;
}
static void text_in_call(const dk_canvas *self, int32_t x, int32_t y, dk_font f, const char *s)
{
    (void)self;
    (void)f;
    text_call(self, x, y, s);
}
static int32_t text_width_in_call(const dk_canvas *self, dk_font f, const char *s)
{
    (void)self;
    (void)f;
    return text_width_call(self, s);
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
    dk_encoder_draw(&canvas, DK_PLACE_CENTER, &value_glyph, 0);
    assert(last_frame == 0);
    dk_encoder_draw(&canvas, DK_PLACE_CENTER, &value_glyph, 127);
    assert(last_frame == 24);
    dk_encoder_draw(&canvas, DK_PLACE_CENTER, &value_glyph, 5000);
    assert(last_frame == 24);
    dk_level_draw(&canvas, DK_PLACE_CENTER, &value_glyph, 64);
    assert(last_frame == 12);
    dk_tune_draw(&canvas, DK_PLACE_CENTER, &value_glyph, -1000);
    assert(last_frame == 0);
    dk_tune_draw(&canvas, DK_PLACE_CENTER, &value_glyph, 0);
    assert(last_frame == 12);
    glyphs = 0;
    dk_encoder_draw(&canvas, DK_PLACE_CENTER, 0, 0);
    dk_encoder_draw(0, DK_PLACE_CENTER, &value_glyph, 0);
    assert(glyphs == 0);
    /* the slot: the icon and the number; the zoom: the icon and "xN" */
    dk_slot_draw(&canvas, DK_PLACE_CENTER, &value_glyph, 150, DK_SLOT_READY, 0);
    assert(!strcmp(last_text, "99"));
    dk_slot_draw(&canvas, DK_PLACE_CENTER, &value_glyph, 3, DK_SLOT_EMPTY, 0);
    assert(!strcmp(last_text, "-"));
    dk_slot_draw(&canvas, DK_PLACE_CENTER, &value_glyph, 3, DK_SLOT_LOADING, 0);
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
    /* the track cell's mark: a 5 column bar on row 10, lit under an outline and dark on a lit cell, none on a cell without a label */
    for (unsigned state = DK_TRACK_CELL_OFF; state <= DK_TRACK_CELL_EMPTY; state++) {
        dk_canvas box = {.width = 13,
                         .height = 13,
                         .fill_rect = rect,
                         .invert_rect = flip_call,
                         .glyph = glyph_call};
        const dk_track_cell cell = {0, (dk_track_cell_state)state, 1};
        memset(pixels, 0, sizeof pixels);
        dk_track_cell_draw(&box, &cell, 0);
        const int lit = state == DK_TRACK_CELL_OFF, dark = state == DK_TRACK_CELL_ON;
        for (int x = 4; x <= 8; x++)
            assert(pixels[10][x] == lit);
        assert(pixels[10][3] == dark && pixels[10][9] == dark);
    }
    /* the trig hint names the last key; 0 and a count past the 16 keys say 16 */
    {
        static const struct {
            uint32_t keys;
            const char *text;
        } hints[] = {
            {16, "TRG 1-16"}, {12, "TRG 1-12"}, {8, "TRG 1-8"}, {0, "TRG 1-16"}, {99, "TRG 1-16"}};
        const dk_canvas screen = {
            .width = 128, .height = 64, .fill_rect = no_rect, .text = text_call};
        for (unsigned i = 0; i < sizeof hints / sizeof hints[0]; i++) {
            dk_trig_hint_draw(&screen, hints[i].keys, 0);
            assert(!strcmp(last_text, hints[i].text));
        }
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
