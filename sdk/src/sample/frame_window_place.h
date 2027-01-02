/* The part of the frame-to-column rule that <dk/sample/frame_window.h> does not offer: a column left or right of the window, for what is drawn across an edge. */
#ifndef DK_SDK_SAMPLE_FRAME_WINDOW_PLACE_H
#define DK_SDK_SAMPLE_FRAME_WINDOW_PLACE_H
#include <dk/sample/frame_window.h>

/** The column of `frame` by the rule of <dk/sample/frame_window.h>, also left or right of the window; the window has at least 2 columns. */
int32_t dk_frame_window_place(const dk_frame_window *w, uint32_t frame);

#endif
