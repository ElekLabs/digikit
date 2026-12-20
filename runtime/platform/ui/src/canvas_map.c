/* dk_canvas over a firmware drawing surface (canvas_map.h). Pure logic. */
#include <stddef.h>
#include "canvas_map.h"

/* The firmware side of a canvas: `self` is the `dk_canvas` that is the first member of a `ui_canvas` (canvas_map.h). */
static const ui_canvas_fw *fw_of(const dk_canvas *self)
{
    return ((const ui_canvas *)self)->fw;
}

/* The largest coordinate a module's call is taken at: anything farther is off the screen by more than a glyph or a frame is wide, and the arithmetic below then cannot overflow. */
enum { COORD_LIMIT = 1 << 20 };
static int32_t coord(int32_t v)
{
    return v < -COORD_LIMIT ? -COORD_LIMIT : v > COORD_LIMIT ? COORD_LIMIT : v;
}

/* Orders the corners and cuts them to the screen. 0 when nothing of the rectangle is on the screen. */
static int clip(const ui_canvas_fw *fw, int32_t *x0, int32_t *y0, int32_t *x1, int32_t *y1)
{
    int32_t t, w = (int32_t)fw->width, h = (int32_t)fw->height;
    if (*x0 > *x1) {
        t = *x0;
        *x0 = *x1;
        *x1 = t;
    }
    if (*y0 > *y1) {
        t = *y0;
        *y0 = *y1;
        *y1 = t;
    }
    if (*x1 < 0 || *y1 < 0 || *x0 >= w || *y0 >= h)
        return 0;
    if (*x0 < 0)
        *x0 = 0;
    if (*y0 < 0)
        *y0 = 0;
    if (*x1 >= w)
        *x1 = w - 1;
    if (*y1 >= h)
        *y1 = h - 1;
    return 1;
}

/* Top-left rows y0..y1 (ordered, on the screen) as the firmware counts rectangle rows. */
static void rows_for_fw(const ui_canvas_fw *fw, int32_t *y0, int32_t *y1)
{
    if (fw->rect_from_bottom) {
        int32_t last = (int32_t)fw->height - 1, t = last - *y1;
        *y1 = last - *y0;
        *y0 = t;
    }
}

static void c_fill(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                   int32_t color)
{
    const ui_canvas_fw *fw = fw_of(self);
    if (!fw || !clip(fw, &x0, &y0, &x1, &y1))
        return;
    rows_for_fw(fw, &y0, &y1);
    fw->fill(fw->bitmap, x0, y0, x1, y1, color);
}

static void c_invert(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1)
{
    const ui_canvas_fw *fw = fw_of(self);
    if (!fw || !clip(fw, &x0, &y0, &x1, &y1))
        return;
    rows_for_fw(fw, &y0, &y1);
    fw->invert(fw->bitmap, x0, y0, x1, y1);
}

/* The four edges as lines of one pixel, each cut to the screen on its own: an edge outside the screen is not drawn. Left and right skip the
   rows of the top and bottom edge. */
static void c_frame(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                    int32_t color)
{
    int32_t t;
    x0 = coord(x0);
    y0 = coord(y0);
    x1 = coord(x1);
    y1 = coord(y1);
    if (x0 > x1) {
        t = x0;
        x0 = x1;
        x1 = t;
    }
    if (y0 > y1) {
        t = y0;
        y0 = y1;
        y1 = t;
    }
    c_fill(self, x0, y0, x1, y0, color);
    if (y1 > y0)
        c_fill(self, x0, y1, x1, y1, color);
    if (y1 - y0 >= 2) {
        c_fill(self, x0, y0 + 1, x0, y1 - 1, color);
        if (x1 > x0)
            c_fill(self, x1, y0 + 1, x1, y1 - 1, color);
    }
}

/* A font number the canvas knows: anything else is the small font. */
static int32_t font_of(dk_font font)
{
    return font == DK_FONT_LARGE ? DK_FONT_LARGE : DK_FONT_SMALL;
}

/* A canvas draws and measures at most this many characters of a text (<dk/platform/canvas.h>). */
enum { TEXT_MAX = 32 };

/* The first TEXT_MAX characters of `s` in `buf` (TEXT_MAX + 1 bytes); `s` itself when it is short enough, so the common call copies nothing. */
static const char *text_cut(const char *s, char *buf)
{
    size_t n = 0;
    while (n < TEXT_MAX && s[n])
        n++;
    if (!s[n])
        return s;
    for (n = 0; n < TEXT_MAX; n++)
        buf[n] = s[n];
    buf[TEXT_MAX] = 0;
    return buf;
}

static int32_t c_text_width_in(const dk_canvas *self, dk_font font, const char *s)
{
    const ui_canvas_fw *fw = fw_of(self);
    char buf[TEXT_MAX + 1];
    return fw && s ? fw->text_width(font_of(font), text_cut(s, buf)) : 0;
}

static int32_t c_text_width(const dk_canvas *self, const char *s)
{
    return c_text_width_in(self, DK_FONT_SMALL, s);
}

static int32_t c_text_height_in(const dk_canvas *self, dk_font font)
{
    const ui_canvas_fw *fw = fw_of(self);
    return fw ? (int32_t)fw->font_h[font_of(font)] : 0;
}

static void c_text_in(const dk_canvas *self, int32_t x, int32_t y, dk_font font, const char *s)
{
    const ui_canvas_fw *fw = fw_of(self);
    int32_t w, f = font_of(font), h;
    char buf[TEXT_MAX + 1];
    if (!fw || !s || !*s)
        return;
    s = text_cut(s, buf);
    x = coord(x);
    y = coord(y);
    h = (int32_t)fw->font_h[f];
    w = fw->text_width(f, s);
    if (x >= (int32_t)fw->width || x + w <= 0 || y >= (int32_t)fw->height || y + h <= 0)
        return;
    fw->text(fw->bitmap, f, x, (int32_t)fw->height - y - h, s);
}

static void c_text(const dk_canvas *self, int32_t x, int32_t y, const char *s)
{
    c_text_in(self, x, y, DK_FONT_SMALL, s);
}

/* The bit order of a word turned around: glyph data has its top row in bit 31, the firmware's Bitmap its bottom row. */
static uint32_t reverse_bits(uint32_t v)
{
    v = ((v >> 1) & 0x55555555u) | ((v & 0x55555555u) << 1);
    v = ((v >> 2) & 0x33333333u) | ((v & 0x33333333u) << 2);
    v = ((v >> 4) & 0x0f0f0f0fu) | ((v & 0x0f0f0f0fu) << 4);
    v = ((v >> 8) & 0x00ff00ffu) | ((v & 0x00ff00ffu) << 8);
    return (v >> 16) | (v << 16);
}

/* The columns of the screen and of the largest glyph the canvas turns in one blit; wider bitmaps go in chunks. */
enum { BLIT_CHUNK = 128 };

static void c_blit(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h,
                   int32_t x, int32_t y)
{
    const ui_canvas_fw *fw = fw_of(self);
    int32_t first, last, row0, row1, i;
    uint32_t rows,
        pixels[BLIT_CHUNK]; /* the pixels are their own mask: only the lit ones are written */
    if (!fw || !fw->blit || !columns || !w || !h || h > 32)
        return;
    x = coord(x);
    y = coord(y);
    first = x < 0 ? -x : 0;
    last = (int32_t)w;
    if (last > (int32_t)fw->width - x)
        last = (int32_t)fw->width - x;
    row0 = y < 0 ? -y : 0;
    row1 = (int32_t)h;
    if (row1 > (int32_t)fw->height - y)
        row1 = (int32_t)fw->height - y;
    if (first >= last || row0 >= row1)
        return;
    /* the visible glyph rows row0..row1-1 sit in the top h bits of a turned word, row r at bit r + 32 - h */
    rows = (row1 - row0 == 32 ? 0xffffffffu : ((1u << (row1 - row0)) - 1u))
           << (row0 + 32 - (int32_t)h);
    for (i = first; i < last;) {
        ui_canvas_bitmap src;
        int32_t n = last - i > BLIT_CHUNK ? BLIT_CHUNK : last - i, j;
        for (j = 0; j < n; j++) {
            pixels[j] = (reverse_bits(columns[i + j]) << (32 - h)) & rows;
        }
        src.vptr = fw->bitmap_vptr;
        src.width = (uint32_t)n;
        src.height = h;
        src.bands = 1;
        src.pixels = pixels;
        src.mask = pixels;
        fw->blit(fw->bitmap, &src, x + i, (int32_t)fw->height - y - (int32_t)h);
        i += n;
    }
}

static void c_glyph(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x, int32_t y)
{
    if (!g || !g->frames || !g->frame_count)
        return;
    if (frame >= g->frame_count)
        frame = g->frame_count - 1u;
    c_blit(self, g->frames + (size_t)frame * g->w, g->w, g->h, x, y);
}

void ui_canvas_bind(ui_canvas *c, const ui_canvas_fw *fw)
{
    c->fw = fw;
    c->canvas.width = fw->width;
    c->canvas.height = fw->height;
    c->canvas.text = c_text;
    c->canvas.fill_rect = c_fill;
    c->canvas.invert_rect = c_invert;
    c->canvas.frame_rect = c_frame;
    c->canvas.text_width = c_text_width;
    c->canvas.text_in = c_text_in;
    c->canvas.text_width_in = c_text_width_in;
    c->canvas.blit = c_blit;
    c->canvas.glyph = c_glyph;
    c->canvas.text_height_in = c_text_height_in;
}

void ui_canvas_clear(ui_canvas *c)
{
    c->canvas.fill_rect(&c->canvas, 0, 0, (int32_t)c->canvas.width - 1,
                        (int32_t)c->canvas.height - 1, 0);
}
