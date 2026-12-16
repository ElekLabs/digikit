/* The range of the progress bar (progress_range.h). */
#include "progress_range.h"

void ui_progress_range(int32_t value, int32_t max, int32_t *out_value, int32_t *out_max)
{
    if (max < 1) {
        *out_value = 0;
        *out_max = 1;
        return;
    }
    if (value < 0)
        value = 0;
    if (value > max)
        value = max;
    uint32_t shift = 0;
    while ((max >> shift) > UI_PROGRESS_SCALE)
        shift++;
    *out_value = value >> shift;
    *out_max = max >> shift;
}
