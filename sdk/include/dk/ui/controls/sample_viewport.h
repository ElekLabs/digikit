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
 * Each call returns 0, or a negative `DK_SAMPLE_VIEWPORT_E_*` code. The calls allocate no memory, and your module logs each cause of a failed call one time.
 * A call that fails changes nothing. But `dk_sample_viewport_sync` with a NULL `out` still takes the markers.
 */
#ifndef DK_UI_CONTROLS_SAMPLE_VIEWPORT_H
#define DK_UI_CONTROLS_SAMPLE_VIEWPORT_H
/* For maintainers: the one implementation is sdk/src/sample/viewport.c, linked into the module that calls it (the VIEWPORT_REFUSED event then names the module as its source).
   `dk_sample_viewport_zoom` is interim: a knob turn becomes an input event of a `dk_sample_viewport_handle` when the input event header has it, and zoom goes. */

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

/**
 * Prepares a state. Call it one time before each other `dk_sample_viewport_*` call. A second call resets the state.
 * @param vp your state, with any content
 * @return 0, or DK_SAMPLE_VIEWPORT_E_NULL
 */
int32_t dk_sample_viewport_init(dk_sample_viewport *vp);

/**
 * Call it when the page opens. It takes the sample length, the width of the plot and the two markers. START becomes the active marker, and the view shows it, in the centre
 * when it was outside. A new length or width first shows the whole sample. Read the view with `dk_sample_viewport_sync`.
 * @param vp an initialised state
 * @param in the sample length, the plot width and the markers
 * @return 0, or a negative `DK_SAMPLE_VIEWPORT_E_*` code that changes nothing
 */
int32_t dk_sample_viewport_enter(dk_sample_viewport *vp, const dk_sample_viewport_in *in);

/**
 * Call it when you draw the page. It takes the two markers and returns the view. The marker that changed since the last call becomes the active one (START when both changed),
 * and the view follows it. A new length or width shows the whole sample. The same values again change nothing.
 * @param vp an initialised state
 * @param in the sample length, the plot width and the markers
 * @param out receives the view; all zeros on an error
 * @return 0, or a negative `DK_SAMPLE_VIEWPORT_E_*` code that changes nothing
 */
int32_t dk_sample_viewport_sync(dk_sample_viewport *vp, const dk_sample_viewport_in *in,
                                dk_sample_viewport_out *out);

/**
 * Gives the loop start marker, the third one, when your plot has one. Call it before `dk_sample_viewport_sync` or `dk_sample_viewport_enter` of the same draw. A frame that differs
 * from the last one becomes the active marker and the view follows it; the first one is only taken. A change of START or END in the same draw goes first.
 * @param vp an initialised state
 * @param frame the frame of the loop start marker
 * @return 0, or a negative `DK_SAMPLE_VIEWPORT_E_*` code that changes nothing
 */
int32_t dk_sample_viewport_loop(dk_sample_viewport *vp, uint32_t frame);

/**
 * Zooms the view by `delta` steps. Step 0 shows the whole sample. Step z shows 2^(z/8) times less of it. The last step is one frame for each column. The active marker keeps its
 * place, and a marker outside the view moves to the centre. The call does nothing before the first `enter` or `sync`. Read the view with the next sync.
 * @param vp an initialised state
 * @param delta the number of steps; more than 0 zooms in
 * @return 0, or a negative `DK_SAMPLE_VIEWPORT_E_*` code
 */
int32_t dk_sample_viewport_zoom(dk_sample_viewport *vp, int32_t delta);

/**
 * Returns the frame for a START or END parameter word: `frames` * `word` / 0x7f00, rounded to the nearest frame (a half goes up).
 * Use it for each marker that you draw or play, so that the picture and the sound agree.
 * @param frames the length of the sample in frames
 * @param word the START or END word, 0 to 0x7f00; a larger word gives the end
 * @return the frame, 0 to `frames`
 */
uint32_t dk_frame_window_frame_of_word(uint32_t frames, uint32_t word);

#endif
