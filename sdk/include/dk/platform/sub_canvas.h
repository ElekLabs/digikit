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

/**
 * Makes the box of `parent` at (x, y), w wide and h high in `out`, counting what it cuts into `cut` (NULL: not counting). An import of the system package. The layout of `dk_sub_canvas` is frozen: the
 * package writes it whole, so a change of it would need another function.
 * @param out the box to write; NULL writes nothing (the call is refused and logged)
 * @param parent the canvas the box lies in; NULL makes an empty box of no width and no height, over a canvas with no pixels (the call is refused and logged)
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
 * @param out the box to write; NULL writes nothing (the call is refused and logged)
 * @param parent the canvas the box lies in; NULL makes an empty box of no width and no height, over a canvas with no pixels (the call is refused and logged)
 * @param x the box's left column in the parent
 * @param y the box's top row in the parent
 * @param w the box's width
 * @param h the box's height
 */
void dk_canvas_sub_into(dk_sub_canvas *out, const dk_canvas *parent, int32_t x, int32_t y,
                        int32_t w, int32_t h);

/**
 * Makes a box of `parent` at (x, y), `w` wide and `h` high, that counts what it cuts into `cut`.
 * A negative size counts as 0. Coordinates are limited by `dk_sub_coord`.
 * @param parent the canvas to draw on; the box does not own it. NULL makes an empty box of no width and no height (the call is refused and logged)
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
    dk_canvas_sub_counted_into(&s, parent, x, y, w, h, cut);
    return s;
}

/**
 * Makes a box of `parent` at (x, y), `w` wide and `h` high. When `parent` is a counted box, the new box counts into the same record.
 * @param parent the canvas to draw on; the box does not own it. NULL makes an empty box of no width and no height (the call is refused and logged)
 * @param x the left edge of the box in the parent
 * @param y the top row of the box in the parent
 * @param w the width
 * @param h the height
 * @return the box, to be kept on the stack of the caller
 */
static inline dk_sub_canvas dk_canvas_sub(const dk_canvas *parent, int32_t x, int32_t y, int32_t w,
                                          int32_t h)
{
    dk_sub_canvas s;
    dk_canvas_sub_into(&s, parent, x, y, w, h);
    return s;
}

#endif
