/* A fake dk_canvas for the host drivers of digikit/mantra: a 128 x 64 bit buffer, the texts drawn (a text is one block of 5 x 5 pixels a character, 6 pixels apart) and a count of the glyphs and bitmaps drawn. The calls follow
 * <dk/platform/canvas.h>. The pictures of the page are made on the reference canvas of the stories instead; this one counts. Included once by a driver. */
#ifndef FAKE_CANVAS_H
#define FAKE_CANVAS_H
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/platform/canvas.h>

#define FAKE_W 128
#define FAKE_H 64
#define FAKE_TEXTS 64

typedef struct fake_canvas {
    dk_canvas base;
    uint8_t px[FAKE_H][FAKE_W];
    char texts[FAKE_TEXTS][40];
    int32_t text_x[FAKE_TEXTS], text_y[FAKE_TEXTS];
    uint32_t text_count;
    uint32_t glyph_count;
    int32_t glyph_x[8], glyph_y[8]; /* where the first glyphs were drawn, on the screen */
} fake_canvas;

static void fake_set(fake_canvas *c, int32_t x, int32_t y, int32_t v)
{
    if (x >= 0 && x < FAKE_W && y >= 0 && y < FAKE_H)
        c->px[y][x] = (uint8_t)v;
}

static void fake_fill(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                      int32_t color)
{
    fake_canvas *c = (fake_canvas *)self;
    for (int32_t y = y0 < y1 ? y0 : y1; y <= (y0 < y1 ? y1 : y0); ++y)
        for (int32_t x = x0 < x1 ? x0 : x1; x <= (x0 < x1 ? x1 : x0); ++x)
            fake_set(c, x, y, color);
}

static void fake_invert(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1)
{
    fake_canvas *c = (fake_canvas *)self;
    for (int32_t y = y0; y <= y1; ++y)
        for (int32_t x = x0; x <= x1; ++x)
            if (x >= 0 && x < FAKE_W && y >= 0 && y < FAKE_H)
                c->px[y][x] ^= 1u;
}

static void fake_frame(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                       int32_t color)
{
    fake_fill(self, x0, y0, x1, y0, color);
    fake_fill(self, x0, y1, x1, y1, color);
    fake_fill(self, x0, y0, x0, y1, color);
    fake_fill(self, x1, y0, x1, y1, color);
}

static int32_t fake_text_width(const dk_canvas *self, const char *text)
{
    (void)self;
    return text ? (int32_t)strlen(text) * 6 : 0;
}

static void fake_text(const dk_canvas *self, int32_t x, int32_t y, const char *text)
{
    fake_canvas *c = (fake_canvas *)self;
    if (c->text_count < FAKE_TEXTS) {
        strncpy(c->texts[c->text_count], text, 39);
        c->text_x[c->text_count] = x;
        c->text_y[c->text_count++] = y;
    }
    for (uint32_t i = 0; text[i]; ++i)
        if (text[i] != ' ')
            for (int32_t dy = 0; dy < 5; ++dy)
                for (int32_t dx = 0; dx < 5; ++dx)
                    fake_set(c, x + (int32_t)i * 6 + dx, y + dy, 1);
}

static void fake_text_in(const dk_canvas *self, int32_t x, int32_t y, dk_font font,
                         const char *text)
{
    (void)font;
    fake_text(self, x, y, text);
}

static int32_t fake_text_width_in(const dk_canvas *self, dk_font font, const char *text)
{
    (void)font;
    return fake_text_width(self, text);
}

static void fake_blit(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h,
                      int32_t x, int32_t y)
{
    fake_canvas *c = (fake_canvas *)self;
    (void)columns;
    (void)w;
    (void)h;
    /* a box draws a glyph through the parent's blit */
    if (c->glyph_count < 8) {
        c->glyph_x[c->glyph_count] = x;
        c->glyph_y[c->glyph_count] = y;
    }
    ++c->glyph_count;
}

static void fake_glyph(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x,
                       int32_t y)
{
    fake_canvas *c = (fake_canvas *)self;
    (void)g;
    (void)frame;
    if (c->glyph_count < 8) {
        c->glyph_x[c->glyph_count] = x;
        c->glyph_y[c->glyph_count] = y;
    }
    ++c->glyph_count;
}

static int32_t fake_text_height_in(const dk_canvas *self, dk_font font)
{
    (void)self;
    return font == DK_FONT_LARGE ? 15 : 6;
}

static void fake_canvas_clear(fake_canvas *c)
{
    memset(c, 0, sizeof *c);
    c->base = (dk_canvas){FAKE_W,          FAKE_H,       fake_text,
                          fake_fill,       fake_invert,  fake_frame,
                          fake_text_width, fake_text_in, fake_text_width_in,
                          fake_blit,       fake_glyph,   fake_text_height_in};
}

/* The lit pixels in the rows `from` to the bottom. */
static uint32_t fake_lit_from(const fake_canvas *c, uint32_t from)
{
    uint32_t n = 0;
    for (uint32_t y = from; y < FAKE_H; ++y)
        for (uint32_t x = 0; x < FAKE_W; ++x)
            n += c->px[y][x];
    return n;
}

static int fake_has_text(const fake_canvas *c, const char *text)
{
    for (uint32_t i = 0; i < c->text_count; ++i)
        if (strcmp(c->texts[i], text) == 0)
            return 1;
    return 0;
}

#endif
