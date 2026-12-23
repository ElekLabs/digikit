/* <dk/platform/sub_canvas.h>: a box inside a `dk_canvas`. The box is itself a `dk_canvas`. Hand-written.

   `dk_canvas_sub` takes a parent canvas and a rectangle of it (x, y, w, h). It returns a value whose calls move the coordinates to the box,
   cut them to the box, and then call the parent. The coordinates are the coordinates of the box: (0, 0) is its top-left pixel, and its
   width and height are w and h. The parent can be a screen, a page or another box. So a component that draws on a `const dk_canvas *` needs
   no origin and no clip. The caller gives it a box. Boxes nest to any depth.
   The code is plain C over the calls of <dk/platform/canvas.h>. It does not allocate and has no static state and no macro.
   The returned value is the whole state. It lives on the stack of the caller.

     dk_sub_canvas box = dk_canvas_sub(canvas, 40, 10, 60, 30);
     dk_param_row_draw(&box.canvas, cells, 2, knob, 0);

   Ownership and lifetime
   - Pass `&box.canvas`. It is the `self` of every call.
   - The parent must outlive the box. The box must not outlive the parent. Both live in the same callback.
   - Move or copy a `dk_sub_canvas` only before the first call on it, and only while its parent is alive.
     After the first call, pass `&box.canvas` of that one value. Never pass a copy of the inner `dk_canvas` (see <dk/platform/canvas.h>).
   - Each nesting level costs about 300 bytes of stack: the value, the 33-byte text buffer and the blit row buffer.
     There is no depth limit. A deep nest uses the stack of the caller.
   - A box can lie partly or wholly outside its parent. The cutting of the parent then applies to what is left.

   What the box cuts, in its own coordinates, in addition to what the parent cuts
   - `fill_rect`, `invert_rect` and `frame_rect`: the rectangle is cut to 0..w-1 and 0..h-1. `frame_rect` cuts each of the four edges on its own, as the providers do.
   - `blit` and `glyph`: the columns and rows outside the box are not drawn. A blit writes only lit pixels, so a cut row keeps its value.
   - `text` and `text_in`: the box cuts a text by whole characters. It cuts a text by whole lines too, except at the edge of the bitmap.
     - The glyph box of the text runs from its top row y (plus the bearing of the font for the first drawn row) to y + the height of the font - 1.
       The font height comes from the `text_height_in` of the parent.
     - The text is not drawn if the glyph box is not wholly in the rows 0..h-1.
       The exception is an edge of the screen bitmap (the rule `dk_sub_text_rows_fit`).
     - The firmware text call cuts rows only where the bitmap ends. It has no rectangle clip.
       If the top or the bottom of the box is the top or the bottom of the bitmap, through every box on the way,
       the box lets a partial line through at that edge. At least one row of it must be inside the box. The bitmap then cuts it, as it cuts the stock lists.
     - At any other edge, inside the screen, the box refuses the partial line, because the device cannot cut there.
     - A drawn text runs from its first character to its last character that fits. A character fits when its cell is wholly in the columns 0..w-1.
       The cell runs from the left edge of the character to the left edge of the next character. The `text_width_in` of the parent measures it.
   - `text_width`, `text_width_in` and `text_height_in` measure. They do not cut.
   - A box draws at most 32 characters of a text, as every canvas does (<dk/platform/canvas.h>).

   Counting what is cut
   - A box made by `dk_canvas_sub_counted` adds to the `dk_clip_count` it is given:
     the lit pixels it cuts (fills with `color` 1, inversions, frames, the lit pixels of a blit or glyph),
     and the visible characters it leaves out of a text (including the characters past the 32 of the cap).
   - A box made by `dk_canvas_sub` inside a counted box counts into the same record. The count holds every cut on the way.
   - The stories runner counts this way. It fails a showcase that cuts anything.
   - A device build never makes a counted box. It pays only for the test of a null pointer. */
#ifndef DK_SUB_CANVAS_H
#define DK_SUB_CANVAS_H
#include <stddef.h>
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/font_metrics.h>

/** A box in a parent canvas; see `struct dk_sub_canvas`. */
typedef struct dk_sub_canvas dk_sub_canvas;
/** What the boxes of a counted tree cut off (see the top of this file). */
typedef struct dk_clip_count {
    uint32_t pixels; /**< lit pixels not drawn */
    uint32_t chars;  /**< visible characters not drawn */
} dk_clip_count;

/**
 * A box in a parent canvas. Make it with `dk_canvas_sub` or `dk_canvas_sub_counted`. Do not fill the members by hand.
 * The caller owns the value (on its stack). The box uses `parent` and `cut` but does not own them.
 */
struct dk_sub_canvas {
    dk_canvas canvas;        /**< first member: the `self` of every call is a pointer to it */
    const dk_canvas *parent; /**< the canvas the box draws on; the caller keeps it alive */
    int32_t x, y;            /**< the top-left pixel of the box in the coordinates of the parent */
    dk_clip_count
        *cut; /**< where this box counts what it cuts, or NULL; the caller keeps it alive */
};

/* Limits of the box code. The largest coordinate used as given is DK_SUB_COORD_LIMIT: the arithmetic below cannot overflow with it. */
enum { DK_SUB_COORD_LIMIT = 1 << 20, DK_SUB_TEXT_MAX = 32, DK_SUB_BLIT_CHUNK = 64 };

/**
 * Limits a coordinate to -DK_SUB_COORD_LIMIT..DK_SUB_COORD_LIMIT, so that the box arithmetic cannot overflow.
 * @param v the coordinate
 * @return `v`, or the nearest limit when `v` is outside the range
 */
static inline int32_t dk_sub_coord(int32_t v)
{
    return v < -DK_SUB_COORD_LIMIT  ? -DK_SUB_COORD_LIMIT
           : v > DK_SUB_COORD_LIMIT ? DK_SUB_COORD_LIMIT
                                    : v;
}

/* Adds `n` cut pixels to the count of the box, when it has one. One call counts at most 0xffffff pixels (fewer than 2^24). */
static inline void dk_sub_count_pixels(const dk_sub_canvas *s, int64_t n)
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
static inline void dk_sub_count_chars(const dk_sub_canvas *s, int32_t n)
{
    if (s->cut && n > 0)
        s->cut->chars += (uint32_t)n;
}

/* Orders the corners of the rectangle, cuts it to the box and moves it into the coordinates of the parent. Returns 0 when nothing of it is in the box.
   `lit` is nonzero for a call that lights pixels: the cut part of the rectangle is then counted. */
static inline int dk_sub_clip(const dk_sub_canvas *s, int32_t *x0, int32_t *y0, int32_t *x1,
                              int32_t *y1, int lit)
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
static inline void dk_sub_fill_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1,
                                    int32_t y1, int32_t color)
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
static inline void dk_sub_invert_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1,
                                      int32_t y1)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    if (dk_sub_clip(s, &x0, &y0, &x1, &y1, 1))
        s->parent->invert_rect(s->parent, x0, y0, x1, y1);
}

/* The `frame_rect` of a box: the four edges as lines of one pixel. Each edge is cut to the box on its own. The left and right edges skip the rows of the top and bottom edges. */
static inline void dk_sub_frame_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1,
                                     int32_t y1, int32_t color)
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
static inline int32_t dk_sub_text_width_in(const dk_canvas *self, dk_font font, const char *text)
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
static inline int32_t dk_sub_text_height_in(const dk_canvas *self, dk_font font)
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
static inline int32_t dk_sub_text_width(const dk_canvas *self, const char *text)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    return s->parent->text_width(s->parent, text);
}

/* Counts the visible characters of text[from..to). A space is not visible. */
static inline int32_t dk_sub_visible(const char *text, int from, int to)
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
static inline void dk_sub_bitmap_edges(const dk_sub_canvas *s, int *top, int *bottom)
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
static inline int dk_sub_text_rows_fit(const dk_sub_canvas *s, int32_t y, int32_t fh,
                                       int32_t bearing)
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
static inline void dk_sub_text_in(const dk_canvas *self, int32_t x, int32_t y, dk_font font,
                                  const char *text)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    char buf[DK_SUB_TEXT_MAX + 1];
    int32_t w = (int32_t)s->canvas.width, from_x = 0, before = 0;
    int first = -1, last = -1, n = 0, i, rest;
    if (!text)
        return;
    while (n < DK_SUB_TEXT_MAX && text[n]) {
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
static inline void dk_sub_text(const dk_canvas *self, int32_t x, int32_t y, const char *text)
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
static inline void dk_sub_blit(const dk_canvas *self, const uint32_t *columns, uint32_t w,
                               uint32_t h, int32_t x, int32_t y)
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
static inline void dk_sub_glyph(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x,
                                int32_t y)
{
    if (!g || !g->frames || !g->frame_count)
        return;
    if (frame >= g->frame_count)
        frame = g->frame_count - 1u;
    dk_sub_blit(self, g->frames + (size_t)frame * g->w, g->w, g->h, x, y);
}

/**
 * Makes a box of `parent` at (x, y), `w` wide and `h` high, that counts what it cuts into `cut`.
 * A negative size counts as 0. Coordinates are limited by `dk_sub_coord`.
 * @param parent the canvas to draw on; the box does not own it
 * @param x the left edge of the box in the parent
 * @param y the top row of the box in the parent
 * @param w the width
 * @param h the height
 * @param cut the record the box counts into; NULL for no counting. The box does not own it
 * @return the box, to be kept on the stack of the caller
 */
static inline dk_sub_canvas dk_canvas_sub_counted(const dk_canvas *parent, int32_t x, int32_t y,
                                                  int32_t w, int32_t h, dk_clip_count *cut)
{
    dk_sub_canvas s;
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
    return s;
}

/**
 * Makes a box of `parent` at (x, y), `w` wide and `h` high. When `parent` is a counted box, the new box counts into the same record.
 * @param parent the canvas to draw on; the box does not own it
 * @param x the left edge of the box in the parent
 * @param y the top row of the box in the parent
 * @param w the width
 * @param h the height
 * @return the box, to be kept on the stack of the caller
 */
static inline dk_sub_canvas dk_canvas_sub(const dk_canvas *parent, int32_t x, int32_t y, int32_t w,
                                          int32_t h)
{
    dk_clip_count *cut = 0;
    if (parent && parent->fill_rect == dk_sub_fill_rect)
        cut = ((const dk_sub_canvas *)parent)->cut;
    return dk_canvas_sub_counted(parent, x, y, w, h, cut);
}

#endif
