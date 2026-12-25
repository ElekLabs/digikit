/* core/ui-components: the boxes of a canvas (<dk/platform/sub_canvas.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. The calls of a box exist once, here:
   a component that cuts to a box calls `dk_canvas_sub_into` and holds none of them. */
#include <dk/platform/sub_canvas.h>
#include "ui_components.h"

/* Adds `n` cut pixels to the count of the box, when it has one. One call counts at most 0xffffff pixels (fewer than 2^24). */
static void dk_sub_count_pixels(const dk_sub_canvas *s, int64_t n)
{
    if (s->cut && n > 0)
        s->cut->pixels +=
            n > 0xffffff ? 0xffffffu : (uint32_t)n; /* one cut is counted up to 0xffffff pixels */
}

/**
 * Adds `n` cut characters to the count of the box. Does nothing when the box has no count or `n` is not above 0.
 * @param s the box
 * @param n the number of visible characters left out
 */
static void dk_sub_count_chars(const dk_sub_canvas *s, int32_t n)
{
    if (s->cut && n > 0)
        s->cut->chars += (uint32_t)n;
}

/* Orders the corners of the rectangle, cuts it to the box and moves it into the coordinates of the parent. Returns 0 when nothing of it is in the box.
   `lit` is nonzero for a call that lights pixels: the cut part of the rectangle is then counted. */
static int dk_sub_clip(const dk_sub_canvas *s, int32_t *x0, int32_t *y0, int32_t *x1, int32_t *y1,
                       int lit)
{
    int32_t t, w = (int32_t)s->canvas.width, h = (int32_t)s->canvas.height;
    int64_t area, kept = 0;
    *x0 = dk_sub_coord(*x0);
    *y0 = dk_sub_coord(*y0);
    *x1 = dk_sub_coord(*x1);
    *y1 = dk_sub_coord(*y1);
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
    area = ((int64_t)*x1 - *x0 + 1) * ((int64_t)*y1 - *y0 + 1);
    if (!(*x1 < 0 || *y1 < 0 || *x0 >= w || *y0 >= h))
        kept = ((int64_t)(*x1 < w ? *x1 : w - 1) - (*x0 > 0 ? *x0 : 0) + 1) *
               ((int64_t)(*y1 < h ? *y1 : h - 1) - (*y0 > 0 ? *y0 : 0) + 1);
    if (lit)
        dk_sub_count_pixels(s, area - kept);
    if (!kept)
        return 0;
    if (*x0 < 0)
        *x0 = 0;
    if (*y0 < 0)
        *y0 = 0;
    if (*x1 >= w)
        *x1 = w - 1;
    if (*y1 >= h)
        *y1 = h - 1;
    *x0 += s->x;
    *x1 += s->x;
    *y0 += s->y;
    *y1 += s->y;
    return 1;
}

/**
 * The `fill_rect` of a box: cuts the rectangle to the box and calls the parent. Draws nothing when the rectangle is outside the box.
 * @param self the box (a `dk_sub_canvas`)
 * @param x0 first corner x, in box coordinates
 * @param y0 first corner y
 * @param x1 second corner x
 * @param y1 second corner y
 * @param color 1 sets the pixels, 0 clears them
 */
static void dk_sub_fill_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                             int32_t color)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    if (dk_sub_clip(s, &x0, &y0, &x1, &y1, color != 0))
        s->parent->fill_rect(s->parent, x0, y0, x1, y1, color);
}

/**
 * The `invert_rect` of a box: cuts the rectangle to the box and calls the parent. Draws nothing when the rectangle is outside the box.
 * @param self the box (a `dk_sub_canvas`)
 * @param x0 first corner x, in box coordinates
 * @param y0 first corner y
 * @param x1 second corner x
 * @param y1 second corner y
 */
static void dk_sub_invert_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1,
                               int32_t y1)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    if (dk_sub_clip(s, &x0, &y0, &x1, &y1, 1))
        s->parent->invert_rect(s->parent, x0, y0, x1, y1);
}

/* The `frame_rect` of a box: the four edges as lines of one pixel. Each edge is cut to the box on its own. The left and right edges skip the rows of the top and bottom edges. */
static void dk_sub_frame_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                              int32_t color)
{
    int32_t t;
    x0 = dk_sub_coord(x0);
    y0 = dk_sub_coord(y0);
    x1 = dk_sub_coord(x1);
    y1 = dk_sub_coord(y1);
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
    dk_sub_fill_rect(self, x0, y0, x1, y0, color);
    if (y1 > y0)
        dk_sub_fill_rect(self, x0, y1, x1, y1, color);
    if (y1 - y0 >= 2) {
        dk_sub_fill_rect(self, x0, y0 + 1, x0, y1 - 1, color);
        if (x1 > x0)
            dk_sub_fill_rect(self, x1, y0 + 1, x1, y1 - 1, color);
    }
}

/**
 * The `text_width_in` of a box: measures with the parent. A box does not cut a measure.
 * @param self the box (a `dk_sub_canvas`)
 * @param font the font
 * @param text the text; NULL gives 0
 * @return the width in pixels
 */
static int32_t dk_sub_text_width_in(const dk_canvas *self, dk_font font, const char *text)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    return s->parent->text_width_in(s->parent, font, text);
}

/**
 * The `text_height_in` of a box: the height of the glyph box of the font, from the parent.
 * @param self the box (a `dk_sub_canvas`)
 * @param font the font
 * @return the height in pixels
 */
static int32_t dk_sub_text_height_in(const dk_canvas *self, dk_font font)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    return s->parent->text_height_in(s->parent, font);
}

/**
 * The `text_width` of a box: measures a small-font text with the parent.
 * @param self the box (a `dk_sub_canvas`)
 * @param text the text; NULL gives 0
 * @return the width in pixels
 */
static int32_t dk_sub_text_width(const dk_canvas *self, const char *text)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    return s->parent->text_width(s->parent, text);
}

/* Counts the visible characters of text[from..to). A space is not visible. */
static int32_t dk_sub_visible(const char *text, int from, int to)
{
    int32_t n = 0;
    for (; from >= 0 && from < to; from++)
        if (text[from] != ' ')
            n++;
    return n;
}

/* Sets `*top` and `*bottom` to 1 when the top or the bottom of the box is the top or the bottom of the screen bitmap. The outermost canvas is the bitmap.
   A box is at an edge of it when it is at that edge of its parent and the parent is. For the bottom, the far side of the box is at or past the far side of the parent.
   For the top, the near side of the box is at or before 0. */
static void dk_sub_bitmap_edges(const dk_sub_canvas *s, int *top, int *bottom)
{
    const dk_canvas *p;
    *top = *bottom = 1;
    for (;;) {
        p = s->parent;
        if (s->y > 0)
            *top = 0;
        if (s->y + (int32_t)s->canvas.height < (int32_t)p->height)
            *bottom = 0;
        if (p->fill_rect != dk_sub_fill_rect)
            return;
        s = (const dk_sub_canvas *)p;
    }
}

/* The one rule of text rows. A text at row y of the box, with a glyph box of fh rows, is drawn in two cases:
   it fits the box, or the bitmap edge cuts what spills out of the box (the box reaches that edge) and at least one row of the text is inside the box.
   At the top, the rule allows `bearing` blank rows above the box. The firmware draws the glyphs `bearing` rows below the top of the box (DK_FONT_*_BEARING, the one source of font metrics).
   At the bottom, the rule tests against the box: y + fh <= h. Capitals do not reach the extra row.
   A box of no height fits nothing. */
static int dk_sub_text_rows_fit(const dk_sub_canvas *s, int32_t y, int32_t fh, int32_t bearing)
{
    int top, bottom;
    int32_t h = (int32_t)s->canvas.height;
    dk_sub_bitmap_edges(s, &top, &bottom);
    if (h <= 0 || y > h - 1 || y + fh - 1 < 0)
        return 0;
    return (y + bearing >= 0 || top) && (y + fh <= h || bottom);
}

/**
 * The `text_in` of a box: draws the characters whose cell is wholly in the box, and only when the rows fit (`dk_sub_text_rows_fit`).
 * Copies at most 32 characters. Counts the characters it leaves out, when the box counts.
 * @param self the box (a `dk_sub_canvas`)
 * @param x the left edge, in box coordinates
 * @param y the top row of the glyph box
 * @param font the font
 * @param text the text; NULL draws nothing
 */
static void dk_sub_text_in(const dk_canvas *self, int32_t x, int32_t y, dk_font font,
                           const char *text)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    char buf[DK_CANVAS_TEXT_MAX + 1];
    int32_t w = (int32_t)s->canvas.width, from_x = 0, before = 0;
    int first = -1, last = -1, n = 0, i, rest;
    if (!text)
        return;
    while (n < DK_CANVAS_TEXT_MAX && text[n]) {
        buf[n] = text[n];
        n++;
    }
    buf[n] = 0;
    rest = n;
    while (s->cut && text[rest]) /* past the 32 characters of the cap */
        rest++;
    x = dk_sub_coord(x);
    y = dk_sub_coord(y);
    if (n && dk_sub_text_rows_fit(s, y, s->parent->text_height_in(s->parent, font),
                                  font == DK_FONT_LARGE ? DK_FONT_LARGE_BEARING
                                                        : DK_FONT_SMALL_BEARING)) {
        for (i = 0; i < n; i++) {
            /* the cell of character i runs from the width of the characters before it to the width with it */
            char keep = buf[i + 1];
            int32_t upto;
            buf[i + 1] = 0;
            upto = s->parent->text_width_in(s->parent, font, buf);
            buf[i + 1] = keep;
            if (x + before >= 0 && x + upto <= w) {
                if (first < 0) {
                    first = i;
                    from_x = x + before;
                }
                last = i;
            } else if (first >= 0) {
                break;
            }
            before = upto;
        }
    }
    /* the characters outside first..last were not drawn (all of them when none was) */
    dk_sub_count_chars(s, dk_sub_visible(text, 0, rest) - dk_sub_visible(text, first, last + 1));
    if (first < 0)
        return;
    buf[last + 1] = 0;
    s->parent->text_in(s->parent, s->x + from_x, s->y + y, font, buf + first);
}

/**
 * The `text` of a box: `text_in` with DK_FONT_SMALL.
 * @param self the box (a `dk_sub_canvas`)
 * @param x the left edge, in box coordinates
 * @param y the top row
 * @param text the text; NULL draws nothing
 */
static void dk_sub_text(const dk_canvas *self, int32_t x, int32_t y, const char *text)
{
    dk_sub_text_in(self, x, y, DK_FONT_SMALL, text);
}

/**
 * The `blit` of a box: draws the part of the bitmap that is in the box. Draws nothing for NULL columns, a zero size or `h` above 32.
 * The caller keeps `columns`. Counts the lit pixels it cuts, when the box counts.
 * @param self the box (a `dk_sub_canvas`)
 * @param columns `w` columns of 32 bits; bit 31 is row 0
 * @param w the number of columns
 * @param h the number of rows, at most 32
 * @param x the left edge of the bitmap, in box coordinates
 * @param y the top row of the bitmap
 */
static void dk_sub_blit(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h,
                        int32_t x, int32_t y)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    uint32_t part[DK_SUB_BLIT_CHUNK], rows;
    int32_t first, last, row0, row1, i;
    if (!columns || !w || !h || h > 32)
        return;
    x = dk_sub_coord(x);
    y = dk_sub_coord(y);
    first = x < 0 ? -x : 0;
    last = w > (uint32_t)DK_SUB_COORD_LIMIT ? DK_SUB_COORD_LIMIT : (int32_t)w;
    if (last > (int32_t)s->canvas.width - x)
        last = (int32_t)s->canvas.width - x;
    row0 = y < 0 ? -y : 0;
    row1 = (int32_t)h;
    if (row1 > (int32_t)s->canvas.height - y)
        row1 = (int32_t)s->canvas.height - y;
    if (s->cut) {
        int64_t lost = 0;
        for (i = 0; i < (int32_t)(w > (uint32_t)DK_SUB_COORD_LIMIT ? DK_SUB_COORD_LIMIT : w); i++) {
            uint32_t col = columns[i];
            int32_t r;
            for (r = 0; r < (int32_t)h; r++)
                if ((col >> (31 - r) & 1u) && (i < first || i >= last || r < row0 || r >= row1))
                    lost++;
        }
        dk_sub_count_pixels(s, lost);
    }
    if (first >= last || row0 >= row1)
        return;
    /* rows row0..row1-1 of the bitmap sit at bits 31 - row; the others are left unlit, which the blit leaves as they were */
    rows = (row1 - row0 == 32 ? 0xffffffffu : ((1u << (row1 - row0)) - 1u)) << (32 - row1);
    for (i = first; i < last;) {
        int32_t n = last - i > DK_SUB_BLIT_CHUNK ? DK_SUB_BLIT_CHUNK : last - i, j;
        for (j = 0; j < n; j++)
            part[j] = columns[i + j] & rows;
        s->parent->blit(s->parent, part, (uint32_t)n, h, s->x + x + i, s->y + y);
        i += n;
    }
}

/**
 * The `glyph` of a box: draws frame `frame` of `g` with `dk_sub_blit`. Draws nothing when `g` is NULL or has no frames.
 * @param self the box (a `dk_sub_canvas`)
 * @param g the glyph; the caller keeps it
 * @param frame the frame; the last frame when too large
 * @param x the left edge, in box coordinates
 * @param y the top row
 */
static void dk_sub_glyph(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x,
                         int32_t y)
{
    if (!g || !g->frames || !g->frame_count)
        return;
    if (frame >= g->frame_count)
        frame = g->frame_count - 1u;
    dk_sub_blit(self, g->frames + (size_t)frame * g->w, g->w, g->h, x, y);
}

/* The canvas under the empty box of a call that was refused: no pixels, and every measure is 0. */
static int32_t dk_sub_none_text_width(const dk_canvas *self, const char *text)
{
    (void)self;
    (void)text;
    return 0;
}

static int32_t dk_sub_none_text_width_in(const dk_canvas *self, dk_font font, const char *text)
{
    (void)self;
    (void)font;
    (void)text;
    return 0;
}

static int32_t dk_sub_none_text_height_in(const dk_canvas *self, dk_font font)
{
    (void)self;
    (void)font;
    return 0;
}

static const dk_canvas dk_sub_none = {.text_width = dk_sub_none_text_width,
                                      .text_width_in = dk_sub_none_text_width_in,
                                      .text_height_in = dk_sub_none_text_height_in};

/* A call with no `out` writes nothing; a call with no `parent` writes an empty box over a canvas with no pixels. Both are logged on the device (a warning event: `what` and 0); a hosted build
   (the host tests) does not log. */
static void dk_sub_refuse(const char *what)
{
#if !__STDC_HOSTED__
    dk_ui_style_refused(what, 0);
#else
    (void)what;
#endif
}

void dk_canvas_sub_counted_into(dk_sub_canvas *out, const dk_canvas *parent, int32_t x, int32_t y,
                                int32_t w, int32_t h, dk_clip_count *cut)
{
    dk_sub_canvas s;
    if (!out) {
        dk_sub_refuse("canvas_sub_out");
        return;
    }
    if (!parent) {
        dk_sub_refuse("canvas_sub_parent");
        parent = &dk_sub_none;
        w = 0;
        h = 0;
    }
    s.canvas.width = (uint32_t)(w < 0 ? 0 : dk_sub_coord(w));
    s.canvas.height = (uint32_t)(h < 0 ? 0 : dk_sub_coord(h));
    s.canvas.text = dk_sub_text;
    s.canvas.fill_rect = dk_sub_fill_rect;
    s.canvas.invert_rect = dk_sub_invert_rect;
    s.canvas.frame_rect = dk_sub_frame_rect;
    s.canvas.text_width = dk_sub_text_width;
    s.canvas.text_in = dk_sub_text_in;
    s.canvas.text_width_in = dk_sub_text_width_in;
    s.canvas.blit = dk_sub_blit;
    s.canvas.glyph = dk_sub_glyph;
    s.canvas.text_height_in = dk_sub_text_height_in;
    s.parent = parent;
    s.x = dk_sub_coord(x);
    s.y = dk_sub_coord(y);
    s.cut = cut;
    *out = s;
}

void dk_canvas_sub_into(dk_sub_canvas *out, const dk_canvas *parent, int32_t x, int32_t y,
                        int32_t w, int32_t h)
{
    dk_clip_count *cut = 0;
    if (parent && parent->fill_rect == dk_sub_fill_rect)
        cut = ((const dk_sub_canvas *)parent)->cut;
    dk_canvas_sub_counted_into(out, parent, x, y, w, h, cut);
}
