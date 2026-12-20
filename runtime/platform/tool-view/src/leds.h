#ifndef TOOL_VIEW_LEDS_H
#define TOOL_VIEW_LEDS_H

#include <stdint.h>

/* UI task only, while the tool has focus. The two track masks use bit 0 for track 1.
 * capture is 0 for idle, 1 for armed and 2 for actual recording. */
void tool_leds_update(uint32_t capture, uint32_t linked, uint32_t eligible);
void tool_leds_release(void);

#endif
