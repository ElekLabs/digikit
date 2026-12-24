/* <dk/page/page.h>: what a canvas page callback receives (`dk_machine_page_set_canvas`, `dk_machine_page_bind`) and the page flags. Hand-written.
   A page is built in `init` with the builder calls of <dk/shared/imports.h> (`dk_machine_add_page`, `dk_fx_add_page`, `dk_machine_page_add_param`,
   `dk_machine_param_set_row`, `dk_machine_page_set_canvas`). The row template (`DK_ROW_*`) and route constants are in <dk/page/gen/page_consts.h>. */
#ifndef DK_PAGE_H
#define DK_PAGE_H
#include <stdint.h>
#include <dk/page/gen/page_consts.h>
#include <dk/platform/canvas.h>
#include <dk/platform/input_event.h>

/* Canvas page (machines 0.13.0). The draw callback of `dk_machine_page_set_canvas` is `void draw(void *arg, const dk_canvas *canvas, const dk_page_state *state)`:
   `canvas` is the one drawing surface of <dk/platform/canvas.h>, here the page's own area, and `state` the page's data below. The input callback is
   `void input(void *arg, const dk_input_event *event, const dk_page_state *state)`: `event` is the one input event of <dk/platform/input_event.h>
   (here always DK_INPUT_ENCODER, `control` the local control of `dk_machine_page_bind_local`, independent of PARAM coarse/p-lock editing) and `state`
   the page's data at the turn, `state->track` the track the turn is for.
   PARAM bindings edit existing words through the firmware; LOCAL bindings never edit a stored word.
   Canvas coordinates are local to its clipped content rectangle. Functions are valid only during draw.
   Callbacks run in the UI task. Do not retain the canvas, the state or the event, or call canvas functions outside draw. */
typedef struct dk_page_state dk_page_state; /* also declared by <dk/shared/imports.h> */
/** The data of a canvas page at one draw or input callback. It is read-only. */
struct dk_page_state {
    uint32_t version;  /**< the version of this struct */
    uint32_t size;     /**< the number of bytes that the service filled */
    uint32_t track;    /**< the track of the page */
    int32_t params[8]; /* current native PARAM values, indexed by encoder position */
    /* Snapshot of this machine's declared parameters, in declaration order.
       word_count is 0..8; registration rejects a larger snapshot. Independent
       of encoder bindings; read-only and valid for this draw only. */
    uint32_t word_count;    /**< the number of values in `word_values` */
    int32_t word_values[8]; /**< the values of the declared parameters, in their order */
    int32_t level;          /* read-only native track level; independent of A-H bindings */
    /* Per declared word: eighths of a semitone for each unit of the value of a DK_ROLE_TUNE word (the pitch reads
       (value / 256 - 64) * step eighths, whatever the device stores); 0 for any other word. Appended: a service older
       than machines 0.12.1 sends a smaller state (size < sizeof). */
    int32_t word_steps[8];
};

/* Page-zero stock overlay: native widgets draw first, then the callback. The
   frame ABI is unchanged. Canvas stays clipped to 99x53 local pixels. Only
   rectangles explicitly filled by the callback are composited; clear each
   intended overlay area before drawing text/glyphs there. Other stock pixels,
   including LEV and page dots outside the canvas, remain intact. Renderer
   internals are adapter-owned and may change without changing this contract. */
#define DK_PAGE_STOCK_OVERLAY 1u
/* Replacement page one may expand left to 107x53 pixels (global x17..123).
   Mutually exclusive with STOCK_OVERLAY; ordinary pages remain 99x53. */
#define DK_PAGE_WIDE_CANVAS 2u
/* The page shows where the voice of its track is playing (<dk/platform/playhead.h>). The owner of the visible page publishes the track while the page is on screen and redraws it about 20
   times a second while the voice sounds, once more after it ends; a page without the flag costs nothing. Needs machines 0.13.3. */
#define DK_PAGE_PLAYHEAD 4u

#endif
