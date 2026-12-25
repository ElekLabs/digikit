/**
 * @file dk/platform/sub_canvas.h
 *
 * A sub canvas is a box inside a `dk_canvas`, and is a canvas too.
 *
 * Use it to give a component its own area. Call `dk_canvas_sub` with the parent canvas and the rectangle (x, y, w, h), and pass `&box.canvas` to the component.
 * (0, 0) is the top-left pixel of the box. The box cuts what is drawn outside it. The parent can be a screen, a page or another box.
 *
 *   dk_sub_canvas box = dk_canvas_sub(canvas, 40, 10, 60, 30);
 *   dk_param_row_draw(&box.canvas, cells, 2, knob, 0);
 *
 * Ownership:
 * - You own the value, usually on the stack. Nothing is allocated.
 * - The parent must stay alive as long as the box. Both live in the same callback.
 * - Copy a `dk_sub_canvas` only before its first call. After that, pass `&box.canvas` of that one value, and do not copy the inner `dk_canvas`.
 * - Each level of boxes uses about 300 bytes of stack. There is no limit on the depth.
 *
 * What the box cuts:
 * - Rectangles are cut to the box. `frame_rect` cuts each of its four edges separately.
 * - `blit` and `glyph` do not draw the columns and rows outside the box.
 * - Text is cut by whole characters and by whole lines. A text is not drawn when not all its rows are inside the box.
 * - At the edge of the screen only, the box lets a part of a line through. At least one row of it must be inside the box.
 * - The `text_width`, `text_width_in` and `text_height_in` calls measure and do not cut. A box draws at most 32 characters, as each canvas does.
 *
 * To count what is cut, make the box with `dk_canvas_sub_counted`. */
#ifndef DK_SUB_CANVAS_H
#define DK_SUB_CANVAS_H
/* For maintainers: plain C over the calls of <dk/platform/canvas.h>, without allocation, static state or macros. The stories runner counts cuts and fails a showcase that cuts anything;
   a device build makes no counted box and pays only for a null test. The row rule at a screen edge is `dk_sub_text_rows_fit`; the firmware text call has no rectangle clip. */
#include <stddef.h>
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/font_metrics.h>

/** A box in a parent canvas. */
typedef struct dk_sub_canvas dk_sub_canvas;
/** The number of lit pixels and characters that the counted boxes did not draw. */
typedef struct dk_clip_count {
    uint32_t pixels; /**< lit pixels not drawn */
    uint32_t chars;  /**< visible characters not drawn, the characters after the 32nd included */
} dk_clip_count;

/**
 * A box in a parent canvas. Make it with `dk_canvas_sub` or `dk_canvas_sub_counted`, and do not set the members yourself.
 * The box uses `parent` and `cut` but does not own them.
 */
struct dk_sub_canvas {
    dk_canvas canvas;        /**< the canvas of the box; pass its address to each call */
    const dk_canvas *parent; /**< the canvas that the box draws on; you keep it alive */
    /** the top-left pixel of the box, in the coordinates of the parent */
    int32_t x, y;
    dk_clip_count *cut; /**< where the box counts what it cuts, or NULL; you keep it alive */
};

/** The limit of a coordinate, the most characters of one text in a box, and the number of columns that a box blits at one time. */
enum { DK_SUB_COORD_LIMIT = 1 << 20, DK_SUB_TEXT_MAX = 32, DK_SUB_BLIT_CHUNK = 64 };

/**
 * Limits a coordinate to the range -DK_SUB_COORD_LIMIT to DK_SUB_COORD_LIMIT, so that the box calculations cannot overflow.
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
 * Writes into `out` a box of `parent` that counts what it cuts into `cut`. `dk_canvas_sub_counted` calls it; use that function.
 * @param out the box to write; NULL writes nothing, and the call logs a warning
 * @param parent the canvas of the box; NULL gives an empty box that draws nothing, and the call logs a warning
 * @param x the left column of the box in the parent
 * @param y the top row of the box in the parent
 * @param w the width of the box
 * @param h the height of the box
 * @param cut the record to count into, or NULL
 */
void dk_canvas_sub_counted_into(dk_sub_canvas *out, const dk_canvas *parent, int32_t x, int32_t y,
                                int32_t w, int32_t h, dk_clip_count *cut);

/**
 * Writes into `out` a box of `parent`. Inside a counted box, the new box counts into the same record. `dk_canvas_sub` calls it; use that function.
 * @param out the box to write; NULL writes nothing, and the call logs a warning
 * @param parent the canvas of the box; NULL gives an empty box that draws nothing, and the call logs a warning
 * @param x the left column of the box in the parent
 * @param y the top row of the box in the parent
 * @param w the width of the box
 * @param h the height of the box
 */
void dk_canvas_sub_into(dk_sub_canvas *out, const dk_canvas *parent, int32_t x, int32_t y,
                        int32_t w, int32_t h);

/**
 * Makes a box of `parent` that counts what it cuts into `cut`. A negative size counts as 0.
 * @param parent the canvas to draw on; NULL gives an empty box that draws nothing, and the call logs a warning
 * @param x the left column of the box in the parent
 * @param y the top row of the box in the parent
 * @param w the width
 * @param h the height
 * @param cut the record that the box counts into, or NULL to count nothing
 * @return the box; keep it on your stack
 */
static inline dk_sub_canvas dk_canvas_sub_counted(const dk_canvas *parent, int32_t x, int32_t y,
                                                  int32_t w, int32_t h, dk_clip_count *cut)
{
    dk_sub_canvas s;
    dk_canvas_sub_counted_into(&s, parent, x, y, w, h, cut);
    return s;
}

/**
 * Makes a box of `parent`. A negative size counts as 0. A box of a counted box counts into the same record.
 * @param parent the canvas to draw on; NULL gives an empty box that draws nothing, and the call logs a warning
 * @param x the left column of the box in the parent
 * @param y the top row of the box in the parent
 * @param w the width
 * @param h the height
 * @return the box; keep it on your stack
 */
static inline dk_sub_canvas dk_canvas_sub(const dk_canvas *parent, int32_t x, int32_t y, int32_t w,
                                          int32_t h)
{
    dk_sub_canvas s;
    dk_canvas_sub_into(&s, parent, x, y, w, h);
    return s;
}

#endif
