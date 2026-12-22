/* <dk/platform/sub_canvas.h>: a box inside a `dk_canvas`, itself a `dk_canvas`. `dk_canvas_sub` takes a parent canvas and a rectangle of it (x, y, w, h) and
   returns a value whose calls translate to the box and cut to it, then call the parent's: coordinates are the box's own (0, 0 is the box's top-left pixel, width and
   height are w and h), whatever the parent is, a screen, a page or another box. A component drawn on a `const dk_canvas *` therefore needs no origin and no clip of its
   own; the caller hands it a box. Boxes nest to any depth. Plain C over the calls of <dk/platform/canvas.h>: no allocation, no static state, no macro; the
   whole state is the returned value, which lives on the caller's stack. Hand-written.

     dk_sub_canvas box = dk_canvas_sub(canvas, 40, 10, 60, 30);
     dk_param_row_draw(&box.canvas, cells, 2, knob, 0);

   Pass `&box.canvas`: it is the `self` of every call. The parent must outlive the box (the same callback), and a box must not outlive its parent. A `dk_sub_canvas` value
   may be moved or copied only before it is first used, and only while its parent is alive; once a call has been made on it, pass `&box.canvas` of the one value and never a
   copy of the inner `dk_canvas` (do not copy a `dk_canvas`, <dk/platform/canvas.h>). Each box costs about 300 bytes of stack per nesting level (the 33-byte text buffer
   and the blit row buffer, with the value itself) and there is no depth limit: a deep nest is the caller's stack.
   What the box cuts, in its own coordinates and on top of what the parent cuts:
   - `fill_rect`, `invert_rect` and `frame_rect` (each of the four edges on its own, as the providers do): the rectangle is cut to 0..w-1 and 0..h-1.
   - `blit` and `glyph`: the columns and rows outside the box are not drawn (the lit pixels are what is written, so a cut row is a row left as it was).
   - `text` and `text_in`: a text is cut by whole characters, and by whole lines except at the edge of the bitmap. A text whose glyph box (its top row y, plus the font's bearing for the first drawn row, to y + the
     font's height - 1, from the parent's `text_height_in`) does not lie wholly in the rows 0..h-1 is not drawn, unless the edge it crosses is an edge of the
     screen bitmap (the one rule, `dk_sub_text_rows_fit`): the firmware text call cuts rows only where the bitmap ends and has no rectangle clip, so a box whose
     bottom (or top) is the bitmap's bottom (or top), through every box on the way, lets a partial line through at that edge (at least one row of it inside the
     box) and the bitmap cuts it, as stock's lists are cut. Any other edge of a box, inside the screen, refuses the partial line: the device cannot cut there.
     A drawn text runs from its first to its last character whose cell, from its left edge to the left edge of the next character (measured with the parent's
     `text_width_in`), lies wholly in the columns 0..w-1.
   - `text_width`, `text_width_in` and `text_height_in` measure, they do not cut.
   A box can count what it cuts: a box made by `dk_canvas_sub_counted` adds, to the `dk_clip_count` it is given, the lit pixels it cuts off (fills with colour 1, inversions,
   frames, the lit pixels of a blit or glyph) and the visible characters it leaves out of a text (and those past the 32 of the cap); a box made by `dk_canvas_sub` inside a
   counted box counts into the same record, so the count holds every cut on the way. The stories runner counts this way and fails a showcase that cuts anything; a device build
   never makes a counted box and pays only the test of a null pointer.
   A box may lie partly or wholly outside its parent; the parent's own cutting then applies to what is left. At most 32 characters of a text are drawn, the rule of every
   canvas (<dk/platform/canvas.h>). */
#ifndef DK_SUB_CANVAS_H
#define DK_SUB_CANVAS_H
#include <stddef.h>
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/font_metrics.h>

typedef struct dk_sub_canvas dk_sub_canvas;
/* What the boxes of a counted tree cut off (see above). */
typedef struct dk_clip_count {
    uint32_t pixels; /* lit pixels not drawn */
    uint32_t chars;  /* visible characters not drawn */
} dk_clip_count;

struct dk_sub_canvas {
    dk_canvas canvas; /* first: the `self` of every call is a pointer to this member */
    const dk_canvas *parent;
    int32_t x, y;       /* the top-left pixel of the box in the parent's coordinates */
    dk_clip_count *cut; /* where this box counts what it cuts, or NULL */
};

/* The largest coordinate taken as it is: the arithmetic below cannot overflow with it. */
enum { DK_SUB_COORD_LIMIT = 1 << 20, DK_SUB_TEXT_MAX = 32, DK_SUB_BLIT_CHUNK = 64 };

static inline int32_t dk_sub_coord(int32_t v)
{
    return v < -DK_SUB_COORD_LIMIT  ? -DK_SUB_COORD_LIMIT
           : v > DK_SUB_COORD_LIMIT ? DK_SUB_COORD_LIMIT
                                    : v;
}

/* The rectangle with its corners ordered and cut to the box, moved into the parent's coordinates; 0 when nothing of it is in the box. */
static inline void dk_sub_count_pixels(const dk_sub_canvas *s, int64_t n)
{
    if (s->cut && n > 0)
        s->cut->pixels +=
            n > 0xffffff ? 0xffffffu : (uint32_t)n; /* one cut is counted up to 2^24 pixels */
}

static inline void dk_sub_count_chars(const dk_sub_canvas *s, int32_t n)
{
    if (s->cut && n > 0)
        s->cut->chars += (uint32_t)n;
}

/* `lit` is nonzero for a call that lights pixels: the cut part of the rectangle is then counted. */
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

static inline void dk_sub_fill_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1,
                                    int32_t y1, int32_t color)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    if (dk_sub_clip(s, &x0, &y0, &x1, &y1, color != 0))
        s->parent->fill_rect(s->parent, x0, y0, x1, y1, color);
}

static inline void dk_sub_invert_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1,
                                      int32_t y1)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    if (dk_sub_clip(s, &x0, &y0, &x1, &y1, 1))
        s->parent->invert_rect(s->parent, x0, y0, x1, y1);
}

/* The four edges as lines of one pixel, each cut to the box on its own: left and right skip the rows of the top and bottom edge. */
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

static inline int32_t dk_sub_text_width_in(const dk_canvas *self, dk_font font, const char *text)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    return s->parent->text_width_in(s->parent, font, text);
}

static inline int32_t dk_sub_text_height_in(const dk_canvas *self, dk_font font)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    return s->parent->text_height_in(s->parent, font);
}

static inline int32_t dk_sub_text_width(const dk_canvas *self, const char *text)
{
    const dk_sub_canvas *s = (const dk_sub_canvas *)self;
    return s->parent->text_width(s->parent, text);
}

/* The visible characters of text[from..to) (the spaces leave nothing to see). */
static inline int32_t dk_sub_visible(const char *text, int from, int to)
{
    int32_t n = 0;
    for (; from >= 0 && from < to; from++)
        if (text[from] != ' ')
            n++;
    return n;
}

/* Whether the top and the bottom of the box are the top and the bottom of the screen bitmap: the outermost canvas is the bitmap, and a box is at an edge of it when it
   is at that edge of its parent (its far side at or past the parent's, for the bottom; its near side at or before 0, for the top) and the parent is. */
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

/* The one text rule of rows: a text at row y of the box with a glyph box of fh rows is drawn when it fits the box, or when what it spills is cut by the bitmap's own edge
   (the box reaches it) and at least one row of it is inside the box. The top allows the blank `bearing` rows above the box (the firmware draws the glyphs `bearing` rows
   below the box top, DK_FONT_*_BEARING, the one font-metrics source); the bottom is judged against the box (y + fh <= h: capitals do not reach the extra row). A box of
   no height fits nothing. */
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

static inline void dk_sub_text(const dk_canvas *self, int32_t x, int32_t y, const char *text)
{
    dk_sub_text_in(self, x, y, DK_FONT_SMALL, text);
}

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

static inline void dk_sub_glyph(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x,
                                int32_t y)
{
    if (!g || !g->frames || !g->frame_count)
        return;
    if (frame >= g->frame_count)
        frame = g->frame_count - 1u;
    dk_sub_blit(self, g->frames + (size_t)frame * g->w, g->w, g->h, x, y);
}

/* The box of `parent` at (x, y), w wide and h high, counting what it cuts into `cut` (NULL: not counting). */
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

/* The box of `parent` at (x, y), w wide and h high; inside a counted box it counts into the same record. */
static inline dk_sub_canvas dk_canvas_sub(const dk_canvas *parent, int32_t x, int32_t y, int32_t w,
                                          int32_t h)
{
    dk_clip_count *cut = 0;
    if (parent && parent->fill_rect == dk_sub_fill_rect)
        cut = ((const dk_sub_canvas *)parent)->cut;
    return dk_canvas_sub_counted(parent, x, y, w, h, cut);
}

#endif
