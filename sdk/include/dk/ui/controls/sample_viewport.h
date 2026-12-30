/**
 * @file dk/ui/controls/sample_viewport.h
 *
 * The sample viewport keeps the zoom and scroll of a waveform that has a START and an END marker.
 *
 * Use it on a page that draws a sample. You keep a `dk_sample_viewport` in your own memory, and you give the sample length, the plot width and the two markers.
 *
 * Call `dk_sample_viewport_init` one time for each state. Call `dk_sample_viewport_enter` when the page opens, and `dk_sample_viewport_sync` in each draw.
 * Call `dk_sample_viewport_zoom` when the user turns the zoom knob. Make a marker frame from a stored START or END word with `dk_frame_window_frame_of_word`.
 *
 * The zoom goes from the whole sample to one frame for each column, and 8 steps double it. The view follows the active marker: START after `dk_sample_viewport_enter`, then the marker that changed last.
 * A plot with a loop start gives it with `dk_sample_viewport_loop` before the other calls of a draw.
 * A new sample length or plot width shows the whole sample again.
 *
 * Each call returns 0, or a negative `DK_SAMPLE_VIEWPORT_E_*` code. The calls allocate no memory.
 * A call that fails changes nothing. But `dk_sample_viewport_sync` with a NULL `out` still takes the markers.
 */
#ifndef DK_UI_CONTROLS_SAMPLE_VIEWPORT_H
#define DK_UI_CONTROLS_SAMPLE_VIEWPORT_H
/* For maintainers: the one implementation is `SampleViewport` of packages/dkcontrols; the runtime's wrappers log each cause once (VIEWPORT_REFUSED). This folder is where the behaviours of
   dkcontrols that a page uses live. `dk_sample_viewport_zoom` is interim: a knob turn becomes an input event of a
   `dk_sample_viewport_handle` when the input event header has it, and zoom goes. */

#include <dk/core/module.h>
#include <dk/sample/frame_window.h>

/** The status of a call: 0, or a negative code. */
enum {
    DK_SAMPLE_VIEWPORT_E_NULL = -1, /**< a NULL pointer */
    DK_SAMPLE_VIEWPORT_E_UNINIT =
        -2, /**< the state was not set up with `dk_sample_viewport_init`; a state of all zeros is not set up */
    DK_SAMPLE_VIEWPORT_E_VERSION = -3, /**< the state has a newer layout than the runtime knows */
};

/** The state of one viewport. You own the memory (32 bytes, 4-byte aligned). Do not read or change it. */
typedef struct dk_sample_viewport {
    uint32_t state[8]; /**< private */
} dk_sample_viewport;
_Static_assert(sizeof(dk_sample_viewport) == 32, "dk_sample_viewport layout");

/** The input of `dk_sample_viewport_enter` and `dk_sample_viewport_sync`. */
typedef struct dk_sample_viewport_in {
    uint32_t frames;      /**< the sample length in frames; 0 for no sample */
    uint32_t width;       /**< the plot width in columns */
    uint32_t start_frame; /**< the START marker, from `dk_frame_window_frame_of_word` */
    uint32_t end_frame;   /**< the END marker, from the same function */
} dk_sample_viewport_in;
_Static_assert(sizeof(dk_sample_viewport_in) == 16, "dk_sample_viewport_in layout");

/** The view that `dk_sample_viewport_sync` writes. A call that fails writes all zeros. */
typedef struct dk_sample_viewport_out {
    dk_frame_window
        window; /**< the visible frames and the plot columns: `first` to `first + span` in `columns` columns */
    uint32_t
        end_active; /**< the active marker, a `dk_range_mark`: 0 for START, 1 for END, 2 for the loop start of `dk_sample_viewport_loop` */
    uint32_t
        ratio_q8; /**< the zoom: sample length divided by view length, times 256; 256 is no zoom */
    uint32_t
        word_per_column; /**< how much a START or END word changes for one column, at least 1; use it for the knob step */
} dk_sample_viewport_out;
_Static_assert(sizeof(dk_sample_viewport_out) == 24, "dk_sample_viewport_out layout");

#endif
