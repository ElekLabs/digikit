/* <dk/sample/frame_window.h>. */
#include "fraction.h"
#include "frame_window_place.h"

int32_t dk_frame_window_column(const dk_frame_window *w, uint32_t frame)
{
    uint32_t span = w->span ? w->span : 1;
    if (w->columns < 2 || frame < w->first)
        return 0;
    if (frame - w->first > span)
        return (int32_t)w->columns - 1;
    return (int32_t)dk_sample_fraction(frame - w->first, w->columns - 1, span);
}

int32_t dk_frame_window_place(const dk_frame_window *w, uint32_t frame)
{
    uint32_t away = frame < w->first ? w->first - frame : frame - w->first;
    int32_t columns = (int32_t)dk_sample_fraction(away, w->columns - 1, w->span ? w->span : 1);
    return frame < w->first ? -columns : columns;
}

uint32_t dk_frame_window_frame(const dk_frame_window *w, uint32_t column)
{
    return w->first +
           dk_sample_fraction(w->span ? w->span : 1, column, w->columns ? w->columns : 1);
}
