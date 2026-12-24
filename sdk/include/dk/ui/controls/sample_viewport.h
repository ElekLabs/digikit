/* <dk/ui/controls/sample_viewport.h>: the zoom and scroll of a sample view (dk_sample_viewport_init, _enter, _sync and _zoom). Hand-written; the calls are declared in <dk/shared/imports.h>. This folder is where the behaviours of dkcontrols that a page uses live.

   One implementation in the runtime (`SampleViewport` of packages/dkcontrols); the state is yours: a `dk_sample_viewport` in your own memory, 32 bytes, 4-byte aligned, opaque. It starts with a header (a u16 size and a
   u16 version, no reserved words) that dk_sample_viewport_init writes and every other call checks: a state that was never initialised (all zero is NOT valid), a null pointer, or a state of a newer layout is refused with a
   negative status (the enum below), nothing changes, and the runtime logs each cause once (VIEWPORT_REFUSED). A page checks the status of init and treats a negative one as its own error. The calls allocate nothing and call nothing.

     static dk_sample_viewport vp;                 // your page state
     dk_sample_viewport_init(&vp);                 // once per state
     // the page is entered: the markers are frames, from the whole stored word (0 to 0x7f00), not its high byte
     dk_sample_viewport_in in = {frames, plot_width, dk_frame_window_frame_of_word(frames, start_word),
                                 dk_frame_window_frame_of_word(frames, end_word)};
     dk_sample_viewport_enter(&vp, &in);
     // each draw: the markers again; the same input changes nothing
     dk_sample_viewport_out view;
     dk_sample_viewport_sync(&vp, &in, &view);     // view.window (a dk_frame_window), view.end_active ...
     // a zoom knob turn: dk_sample_viewport_zoom(&vp, delta); the next sync reads the view

   Zoom: step z is the ratio 2^(z/8), from the whole sample to one frame per column; the active marker keeps its place on the plot (a marker outside the view is brought to the centre).
   dk_sample_viewport_zoom(delta) is interim: a knob turn becomes an input event of dk_sample_viewport_handle(&state, const dk_input_event *) when the input event header exists, and zoom goes.
   The active marker is START when the page is entered (dk_sample_viewport_enter), then the marker whose frame changed last (START when both changed). When it leaves the view the view follows it
   and keeps it at the edge it left by; a move larger than the view centres it. A new sample length or plot width resets to the whole sample. The view is `first ..= first + span`, so a
   marker at the end of the sample (frame `frames`) is inside it. `word_per_column` is how many raw word units one column is worth, for a knob step of about one or two columns. */
#ifndef DK_UI_CONTROLS_SAMPLE_VIEWPORT_H
#define DK_UI_CONTROLS_SAMPLE_VIEWPORT_H

#include <dk/core/module.h>
#include <dk/sample/frame_window.h>

/* The status of a call: 0, or a negative cause (the runtime has logged it once). */
enum {
    DK_SAMPLE_VIEWPORT_E_NULL = -1,    /* a null pointer */
    DK_SAMPLE_VIEWPORT_E_UNINIT = -2,  /* the state was not given to dk_sample_viewport_init */
    DK_SAMPLE_VIEWPORT_E_VERSION = -3, /* the state is of a newer layout than the runtime knows */
};

/* The state of SampleViewport in packages/dkcontrols (eight words). Opaque: use dk_sample_viewport_*. */
typedef struct dk_sample_viewport {
    uint32_t state[8]; /**< the state words; opaque */
} dk_sample_viewport;
_Static_assert(sizeof(dk_sample_viewport) == 32, "dk_sample_viewport layout");

/* The inputs of dk_sample_viewport_enter and dk_sample_viewport_sync (ViewportInput). */
typedef struct dk_sample_viewport_in {
    uint32_t frames;      /* the sample length in frames (0 for none) */
    uint32_t width;       /* the plot width in columns */
    uint32_t start_frame; /* the START marker, from dk_frame_window_frame_of_word */
    uint32_t end_frame;   /* the END marker */
} dk_sample_viewport_in;
_Static_assert(sizeof(dk_sample_viewport_in) == 16, "dk_sample_viewport_in layout");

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
