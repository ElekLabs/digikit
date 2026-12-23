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

/**
 * Makes the box of `parent` at (x, y), w wide and h high in `out`, counting what it cuts into `cut` (NULL: not counting). An import of the system package. The layout of `dk_sub_canvas` is frozen: the
 * package writes it whole, so a change of it would need another function.
 * @param out the box to write
 * @param parent the canvas the box lies in
 * @param x the box's left column in the parent
 * @param y the box's top row in the parent
 * @param w the box's width
 * @param h the box's height
 * @param cut the record to count into, or NULL
 */
void dk_canvas_sub_counted_into(dk_sub_canvas *out, const dk_canvas *parent, int32_t x, int32_t y,
                                int32_t w, int32_t h, dk_clip_count *cut);

/**
 * Makes the box of `parent` at (x, y), w wide and h high in `out`; inside a counted box it counts into the same record. An import of the system package.
 * @param out the box to write
 * @param parent the canvas the box lies in
 * @param x the box's left column in the parent
 * @param y the box's top row in the parent
 * @param w the box's width
 * @param h the box's height
 */
void dk_canvas_sub_into(dk_sub_canvas *out, const dk_canvas *parent, int32_t x, int32_t y,
                        int32_t w, int32_t h);

/* The box of `parent` at (x, y), w wide and h high, counting what it cuts into `cut` (NULL: not counting). */
static inline dk_sub_canvas dk_canvas_sub_counted(const dk_canvas *parent, int32_t x, int32_t y,
                                                  int32_t w, int32_t h, dk_clip_count *cut)
{
    dk_sub_canvas s;
    dk_canvas_sub_counted_into(&s, parent, x, y, w, h, cut);
    return s;
}

/* The box of `parent` at (x, y), w wide and h high; inside a counted box it counts into the same record. */
static inline dk_sub_canvas dk_canvas_sub(const dk_canvas *parent, int32_t x, int32_t y, int32_t w,
                                          int32_t h)
{
    dk_sub_canvas s;
    dk_canvas_sub_into(&s, parent, x, y, w, h);
    return s;
}

#endif
