/* The range core/ui hands the firmware's progress window (dk_ui_progress_set): pure, no firmware, so the host tests it. The firmware paints `value * width / max` in 32 bits (finding 188,
   section 2.5), so a large `max` would overflow the product and a `value` outside [0, max] would draw outside the bar. What the module gets, whatever it passes:
   - max < 1: no range, so an empty bar (value 0 of 1);
   - value < 0: 0; value > max: max (a full bar);
   - max above UI_PROGRESS_SCALE: both shifted right by the same number of bits until max fits, so the product stays within 32 bits for any bar width up to 2047 (the window is 80 wide);
     the bar is as exact as its pixels, and no 64-bit division is needed. */
#ifndef DK_UI_PROGRESS_RANGE_H
#define DK_UI_PROGRESS_RANGE_H
#include <stdint.h>

#define UI_PROGRESS_SCALE 0xfffff

/* The value and max the firmware is given for the module's `value` and `max`. */
void ui_progress_range(int32_t value, int32_t max, int32_t *out_value, int32_t *out_max);

#endif
