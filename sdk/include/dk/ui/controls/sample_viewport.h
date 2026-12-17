/* <dk/ui/controls/sample_viewport.h>: the zoom and scroll of a sample view (dk_sample_viewport_sync, _zoom and _frame). Hand-written; the calls are declared in <dk/gen/imports.h>. This folder is where the behaviours of dkcontrols that a page uses live.

   One implementation in the runtime (`SampleViewport` of packages/dkcontrols); the state is yours: a `dk_sample_viewport` in your own memory, 28 bytes, 4-byte aligned, opaque. All zero
   is valid (nothing seen yet): the first sync takes the sample and shows it whole. The calls are pure: no allocation, no callback, no other state; the same inputs again change nothing.

     dk_sample_viewport vp;                       // static or in your page state, zeroed
     // each draw: the markers are frames, from the whole stored word (0 to 0x7f00), not its high byte
     dk_sample_viewport_in in = {frames, plot_width, dk_sample_viewport_frame(frames, start_word),
                                 dk_sample_viewport_frame(frames, end_word), entering};
     dk_sample_viewport_out view;
     dk_sample_viewport_sync(&vp, &in, &view);    // view.window (a dk_frame_window), view.end_active ...
     // a zoom knob turn: dk_sample_viewport_zoom(&vp, delta); the next sync reads the view

   Zoom: step z is the ratio 2^(z/8), from the whole sample to one frame per column; the active marker keeps its place on the plot (a marker outside the view is brought to the centre).
   The active marker is START when the page is entered (`entering` set), then the marker whose frame changed last (START when both changed). When it leaves the view the view follows it
   and keeps it at the edge it left by; a move larger than the view centres it. A new sample length or plot width resets to the whole sample. The view is `first ..= first + span`, so a
   marker at the end of the sample (frame `frames`) is inside it. `word_per_column` is how many raw word units one column is worth, for a knob step of about one or two columns. */
#ifndef DK_UI_CONTROLS_SAMPLE_VIEWPORT_H
#define DK_UI_CONTROLS_SAMPLE_VIEWPORT_H

#include <dk/core/module.h>
#include <dk/sample/frame_window.h>

/* The state of SampleViewport in packages/dkcontrols (seven words). Opaque: use dk_sample_viewport_*. */
typedef struct dk_sample_viewport {
    uint32_t state[7];
} dk_sample_viewport;
_Static_assert(sizeof(dk_sample_viewport) == 28, "dk_sample_viewport layout");

/* The inputs of dk_sample_viewport_sync (ViewportInput). */
typedef struct dk_sample_viewport_in {
    uint32_t frames;      /* the sample length in frames (0 for none) */
    uint32_t width;       /* the plot width in columns */
    uint32_t start_frame; /* the START marker, from dk_sample_viewport_frame */
    uint32_t end_frame;   /* the END marker */
    uint32_t entering;    /* nonzero when the page was just entered */
} dk_sample_viewport_in;
_Static_assert(sizeof(dk_sample_viewport_in) == 20, "dk_sample_viewport_in layout");

/* The view dk_sample_viewport_sync writes (ViewportReading). */
typedef struct dk_sample_viewport_out {
    dk_frame_window
        window; /* the visible frames and the plot's columns: the view is first ..= first + span, in `width` columns */
    uint32_t end_active;      /* 1 when END is the active marker, 0 for START */
    uint32_t ratio_q8;        /* the zoom as a Q8 ratio of the sample to the view (256 is 1x) */
    uint32_t word_per_column; /* the raw word units one column is worth, at least 1 */
} dk_sample_viewport_out;
_Static_assert(sizeof(dk_sample_viewport_out) == 24, "dk_sample_viewport_out layout");

#endif
