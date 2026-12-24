/**
 * @file dk/page/page.h
 *
 * The page state is the data that the draw and input functions of your own parameter page get.
 *
 * Use it when you draw a page yourself with `dk_machine_page_set_canvas`. Build the page in `init` with `dk_machine_add_page`. An effect page cannot have your own draw function.
 *
 * The draw function is `void draw(void *arg, const dk_canvas *canvas, const dk_page_state *state)`. The canvas is the area of the page only.
 * The input function is `void input(void *arg, const dk_input_event *event, const dk_page_state *state)`, for the knobs that you bind with `dk_machine_page_bind_local`.
 * The event is `DK_INPUT_ENCODER` and `control` is your local control. A local control never changes a stored value.
 * Both run in the UI task. Do not keep the canvas, the state or the event, and draw only in the draw function.
 *
 * Page flags: `DK_PAGE_STOCK_OVERLAY` draws the stock page first, then your function; only the rectangles that you fill cover it. The canvas is 99 x 53 pixels.
 * `DK_PAGE_WIDE_CANVAS` makes the canvas of the second page 107 x 53 pixels. The first page cannot use it. `DK_PAGE_STOCK_OVERLAY` is for the first page only.
 * `DK_PAGE_PLAYHEAD` redraws the page about 20 times a second while the voice of its track sounds, and one time after it ends (<dk/platform/playhead.h>). It needs machines 0.13.3.
 *
 * The route and row constants are in <dk/page/gen/page_consts.h>.
 */
#ifndef DK_PAGE_H
#define DK_PAGE_H
/* For maintainers: canvas pages came with machines 0.13.0. A stock overlay composites only the rectangles that the callback filled; the renderer internals are owned by the adapter and can change
   without a change of this contract. The wide canvas is global x 17 to 123. */
#include <stdint.h>
#include <dk/page/gen/page_consts.h>
#include <dk/platform/canvas.h>
#include <dk/platform/input_event.h>

typedef struct dk_page_state dk_page_state; /**< The page state type. */
/** The data of your page for one call of a draw or input function. Read only, and valid only in that call. */
struct dk_page_state {
    uint32_t version; /**< the version of this struct */
    uint32_t size;  /**< the number of bytes that are filled; a field past this size is not there */
    uint32_t track; /**< the track; in the input function, the track of the knob turn */
    int32_t params[8]; /**< the values of the page's parameters, by knob position (A to H) */
    uint32_t
        word_count; /**< the number of values in `word_values`, 0 to 8; a machine with more than 8 is refused */
    int32_t word_values
        [8];       /**< the values of the parameters that your machine declares, in that order */
    int32_t level; /**< the level of the track */
    /**
     * For each parameter with the role `DK_ROLE_TUNE`: the step of its pitch, in eighths of a semitone for each unit of its value. 0 for other parameters.
     * The pitch is `(value / 256 - 64) * step` eighths. Machines before 0.12.1 do not fill it: check `size`.
     */
    int32_t word_steps[8];
};

/** The page is drawn over the stock page: only the rectangles that you fill cover it. The canvas is 99 x 53 pixels. */
#define DK_PAGE_STOCK_OVERLAY 1u
/** The second page is 107 x 53 pixels. Not with DK_PAGE_STOCK_OVERLAY. */
#define DK_PAGE_WIDE_CANVAS 2u
/** The page shows where the voice of its track plays (<dk/platform/playhead.h>). Needs machines 0.13.3. */
#define DK_PAGE_PLAYHEAD 4u

#endif
