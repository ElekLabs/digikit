/* <dk/ui/sub_canvas_c.h> (superseded by milestone A's `dk_canvas_sub`; removed when A merges): a box inside a canvas, so a component draws in a region without knowing where it sits. The caller keeps a `dk_sub_canvas` on its stack and
   opens it on a parent canvas:

       dk_sub_canvas sub;
       const dk_canvas *box = dk_sub_canvas_open(&sub, canvas, 10, 8, 40, 20);
       dk_value_bar_draw(box, 2, 2, 30, v, 127);   // (0, 0) is the box's top-left pixel; nothing leaves the box
       dk_sub_canvas_close(&sub);

   Every call of `box` is translated by the box's place and clipped to it (and to the parent's clip: a box opened on a box is flattened onto the root canvas, so the
   cost does not grow with the depth). `width` and `height` are the box's. Fills, inverts, frames, glyphs and blits clip pixel by pixel. Text clips by character, because a
   canvas has no partial text: a character is drawn only when its whole box is inside the clip. Measures go to the parent.
   The canvas calls carry no context pointer, so the box in use is a static of the including file: only the box opened last is valid, and `dk_sub_canvas_close` makes
   the one it was opened on current again (strict nesting). Use the box only inside the callback that opened it; it is not for another thread or task.
   Nothing is allocated; no change to the provider. */
#ifndef DK_UI_SUB_CANVAS_H
#define DK_UI_SUB_CANVAS_H
#include <dk/platform/canvas.h>
#include <dk/design/font_metrics.h>

typedef struct dk_sub_canvas dk_sub_canvas;
struct dk_sub_canvas {
    dk_canvas canvas;      /* first: a pointer to the box's canvas is a pointer to the box */
    const dk_canvas *root; /* the canvas that is no box */
    int32_t ox, oy;        /* box (0, 0) in root coordinates */
    int32_t cx0, cy0, cx1,
        cy1; /* the clip in root coordinates, inclusive; empty when cx0 > cx1 or cy0 > cy1 */
    dk_sub_canvas *previous;
};

static dk_sub_canvas *dk_sub_canvas_current;

/* The clip of a pixel rectangle given in box coordinates, in root coordinates; 0 when nothing is left. */
static inline int dk_sub_canvas_clip(const dk_sub_canvas *s, int32_t *x0, int32_t *y0, int32_t *x1,
                                     int32_t *y1)
{
    int32_t t;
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
    *x0 += s->ox;
    *x1 += s->ox;
    *y0 += s->oy;
    *y1 += s->oy;
    if (*x0 < s->cx0)
        *x0 = s->cx0;
    if (*y0 < s->cy0)
        *y0 = s->cy0;
    if (*x1 > s->cx1)
        *x1 = s->cx1;
    if (*y1 > s->cy1)
        *y1 = s->cy1;
    return *x0 <= *x1 && *y0 <= *y1;
}

static inline void dk_sub_canvas_fill_rect(int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                                           int32_t color)
{
    const dk_sub_canvas *s = dk_sub_canvas_current;
    if (dk_sub_canvas_clip(s, &x0, &y0, &x1, &y1))
        s->root->fill_rect(x0, y0, x1, y1, color);
}
static inline void dk_sub_canvas_invert_rect(int32_t x0, int32_t y0, int32_t x1, int32_t y1)
{
    const dk_sub_canvas *s = dk_sub_canvas_current;
    if (dk_sub_canvas_clip(s, &x0, &y0, &x1, &y1))
        s->root->invert_rect(x0, y0, x1, y1);
}
/* The outline as four clipped bars: a corner outside the clip loses only its own edge. */
static inline void dk_sub_canvas_frame_rect(int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                                            int32_t color)
{
    int32_t t;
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
    dk_sub_canvas_fill_rect(x0, y0, x1, y0, color);
    if (y1 > y0)
        dk_sub_canvas_fill_rect(x0, y1, x1, y1, color);
    if (y1 - y0 > 1) {
        dk_sub_canvas_fill_rect(x0, y0 + 1, x0, y1 - 1, color);
        if (x1 > x0)
            dk_sub_canvas_fill_rect(x1, y0 + 1, x1, y1 - 1, color);
    }
}

static inline void dk_sub_canvas_text_in(int32_t x, int32_t y, dk_font font, const char *text)
{
    const dk_sub_canvas *s = dk_sub_canvas_current;
    const int32_t height = font == DK_FONT_LARGE ? DK_FONT_LARGE_HEIGHT : DK_FONT_SMALL_HEIGHT;
    const int32_t spacing = font == DK_FONT_LARGE ? DK_FONT_LARGE_SPACING : DK_FONT_SMALL_SPACING;
    char one[2] = {0, 0};
    if (!text || y + s->oy < s->cy0 || y + s->oy + height - 1 > s->cy1)
        return;
    x += s->ox;
    y += s->oy;
    if (x >= s->cx0 && x + s->root->text_width_in(font, text) - 1 <= s->cx1) {
        s->root->text_in(x, y, font, text);
        return;
    }
    for (; *text; text++) {
        int32_t w;
        one[0] = *text;
        w = s->root->text_width_in(font, one);
        if (x >= s->cx0 && x + w - 1 <= s->cx1)
            s->root->text_in(x, y, font, one);
        x += w + spacing;
        if (x > s->cx1)
            return;
    }
}
static inline void dk_sub_canvas_text(int32_t x, int32_t y, const char *text)
{
    dk_sub_canvas_text_in(x, y, DK_FONT_SMALL, text);
}
static inline int32_t dk_sub_canvas_text_width(const char *text)
{
    return dk_sub_canvas_current->root->text_width(text);
}
static inline int32_t dk_sub_canvas_text_width_in(dk_font font, const char *text)
{
    return dk_sub_canvas_current->root->text_width_in(font, text);
}

static inline void dk_sub_canvas_blit(const uint32_t *columns, uint32_t w, uint32_t h, int32_t x,
                                      int32_t y)
{
    const dk_sub_canvas *s = dk_sub_canvas_current;
    uint32_t keep = 0, first, last, n;
    int32_t at;
    uint32_t chunk[32];
    if (!columns || !w || !h || h > 32)
        return;
    x += s->ox;
    y += s->oy;
    /* the rows inside the clip: row r is lit at y + r; bit 31 is row 0 */
    for (uint32_t r = 0; r < h; r++)
        if (y + (int32_t)r >= s->cy0 && y + (int32_t)r <= s->cy1)
            keep |= 0x80000000u >> r;
    if (!keep)
        return;
    first = x >= s->cx0 ? 0 : (uint32_t)(s->cx0 - x);
    last = x + (int32_t)w - 1 <= s->cx1 ? w : (x > s->cx1 ? 0 : (uint32_t)(s->cx1 - x + 1));
    for (uint32_t col = first; col < last; col += n) {
        n = last - col < 32 ? last - col : 32;
        for (uint32_t k = 0; k < n; k++)
            chunk[k] = columns[col + k] & keep;
        at = x + (int32_t)col;
        s->root->blit(chunk, n, h, at, y);
    }
}
static inline void dk_sub_canvas_glyph(const dk_glyph *g, uint32_t frame, int32_t x, int32_t y)
{
    if (!g || !g->frame_count)
        return;
    if (frame >= g->frame_count)
        frame = (uint32_t)g->frame_count - 1;
    dk_sub_canvas_blit(g->frames + (uint32_t)frame * g->w, g->w, g->h, x, y);
}

/* Opens the box (x, y, w, h) of `parent` (the box's own coordinates start at its top-left pixel) and makes it the box in use; returns its canvas. A box wholly outside
   the parent clips everything. */
static inline const dk_canvas *dk_sub_canvas_open(dk_sub_canvas *s, const dk_canvas *parent,
                                                  int32_t x, int32_t y, int32_t w, int32_t h)
{
    const dk_sub_canvas *p =
        parent->fill_rect == dk_sub_canvas_fill_rect ? (const dk_sub_canvas *)parent : 0;
    int32_t bx0, by0, bx1, by1;
    s->canvas = *parent;
    s->canvas.width = w > 0 ? (uint32_t)w : 0;
    s->canvas.height = h > 0 ? (uint32_t)h : 0;
    s->canvas.text = dk_sub_canvas_text;
    s->canvas.fill_rect = dk_sub_canvas_fill_rect;
    s->canvas.invert_rect = dk_sub_canvas_invert_rect;
    s->canvas.frame_rect = dk_sub_canvas_frame_rect;
    s->canvas.text_width = dk_sub_canvas_text_width;
    s->canvas.text_in = dk_sub_canvas_text_in;
    s->canvas.text_width_in = dk_sub_canvas_text_width_in;
    s->canvas.blit = dk_sub_canvas_blit;
    s->canvas.glyph = dk_sub_canvas_glyph;
    if (p) {
        s->root = p->root;
        s->ox = p->ox + x;
        s->oy = p->oy + y;
        bx0 = p->cx0;
        by0 = p->cy0;
        bx1 = p->cx1;
        by1 = p->cy1;
    } else {
        s->root = parent;
        s->ox = x;
        s->oy = y;
        bx0 = 0;
        by0 = 0;
        bx1 = (int32_t)parent->width - 1;
        by1 = (int32_t)parent->height - 1;
    }
    s->cx0 = s->ox > bx0 ? s->ox : bx0;
    s->cy0 = s->oy > by0 ? s->oy : by0;
    s->cx1 = s->ox + w - 1 < bx1 ? s->ox + w - 1 : bx1;
    s->cy1 = s->oy + h - 1 < by1 ? s->oy + h - 1 : by1;
    s->previous = dk_sub_canvas_current;
    dk_sub_canvas_current = s;
    return &s->canvas;
}

static inline void dk_sub_canvas_close(dk_sub_canvas *s)
{
    dk_sub_canvas_current = s->previous;
}
#endif
