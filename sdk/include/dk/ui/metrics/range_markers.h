/* <dk/ui/metrics/range_markers.h>: the measurements of the range markers (<dk/ui/widgets/range_markers.h>). The stock source is the Digitakt II slice editor (finding 207 section 6 [V]): a flag is a
   lit box of 6 x 7 (the line's column included) with a clear window of 4 x 5 holding a small arrow, and the slice line is dotted (lit on every second row). The Digitone II and the Syntakt have no
   stock waveform view [V]: they use this look. Our additions, forced by the 1-bit canvas or kept because they carry information: a clear halo of 1 pixel round every mark (a mark reads over
   a loud waveform), the rail between the markers, and the arrow of a marker outside the view. */
#ifndef DK_UI_METRICS_RANGE_MARKERS_H
#define DK_UI_METRICS_RANGE_MARKERS_H

enum {
    DK_RANGE_FLAG_W = 6,   /* a flag, the line's column included (finding 207 section 6) */
    DK_RANGE_FLAG_H = 7,   /* its height; START's flag is at the top, END's at the bottom */
    DK_RANGE_WINDOW_W = 4, /* the clear window in the flag */
    DK_RANGE_WINDOW_H = 5,
    DK_RANGE_DOT_PITCH =
        2, /* the dotted line of the marker that is not active: lit on every second row */
    DK_RANGE_HALO = 1,    /* clear pixels round a mark */
    DK_RANGE_ARROW_W = 3, /* the arrow of a marker outside the view */
    DK_RANGE_ARROW_H = 5
};

#endif
