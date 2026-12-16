/* <dk/ui/metrics/waveform.h>: the measurements of the waveform view. The stock source is the Digitakt II slice editor (finding 207 section 6 [V], ManualSliceEditorView): a flag is a lit box of 6 x 7 (the
   line's column included) with a clear window of 4 x 5 holding a small arrow, the slice line is dotted (lit on every second row), and the peaks are one vertical line for each column, no axis or grid, a silent
   column one pixel. The Digitone II and the Syntakt have no stock waveform view and no stock waveform component [V]: they use this look, so the one component draws the same on all three devices.
   Our own additions, forced by the canvas (1 bit, no XOR) or kept from the SHOT page because they carry information: a clear halo of 1 pixel round every mark (so a mark reads over a loud waveform), the
   playhead 2 pixels wide (stock XORs a 1 pixel line; there is no XOR here), the zero line while there is no waveform, the rail between the markers, and the arrows of a marker outside the view. The one source of
   the component (<dk/ui/components/waveform.h>). */
#ifndef DK_UI_METRICS_WAVEFORM_H
#define DK_UI_METRICS_WAVEFORM_H

enum {
    DK_WAVEFORM_FLAG_W = 6,   /* a flag, the line's column included (finding 207 section 6) */
    DK_WAVEFORM_FLAG_H = 7,   /* its height; START's flag is at the top, END's at the bottom */
    DK_WAVEFORM_WINDOW_W = 4, /* the clear window in the flag */
    DK_WAVEFORM_WINDOW_H = 5,
    DK_WAVEFORM_DOT_PITCH =
        2, /* the dotted line of the marker that is not active: lit on every second row */
    DK_WAVEFORM_HALO = 1,    /* clear pixels round a mark: a mark is seen over any waveform */
    DK_WAVEFORM_ARROW_W = 3, /* the arrow of a marker outside the view */
    DK_WAVEFORM_ARROW_H = 5,
    DK_WAVEFORM_MARGIN = 2,         /* rows kept clear above and below the loudest peak */
    DK_WAVEFORM_GAIN_MAX_Q8 = 2048, /* the display gain of a quiet sample, up to 8x */
    DK_WAVEFORM_PLAYHEAD_W =
        2, /* wider than the 1 pixel marker line, so the two cannot be taken for each other */
    DK_WAVEFORM_STATUS_PAD = 2 /* clear pixels round the status text */
};

#endif
