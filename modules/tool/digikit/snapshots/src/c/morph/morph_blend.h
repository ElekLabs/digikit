/* morph_blend: the value of one knob at a position between A (0) and B (MORPH_END). A number moves in a line; a choice is at A or at B and switches at the
   middle, with a dead zone so that a controller that trembles there does not switch it to and fro. Pure. */
#ifndef DK_SNAPSHOTS_MORPH_BLEND_H
#define DK_SNAPSHOTS_MORPH_BLEND_H
#include <stdint.h>

#define MORPH_STEP 256                   /* one knob step of the position */
#define MORPH_END (127 * MORPH_STEP)     /* all of B */
#define MORPH_MIDDLE (64 * MORPH_STEP)   /* a choice switches here */
#define MORPH_DEAD_ZONE (2 * MORPH_STEP) /* to either side of the middle */

int16_t morph_number(int16_t at_a, int16_t at_b, int32_t position);
/* Whether a choice is on the side of B. `was_b`: 1 when it is there now, 0 when it is at A, -1 when it is at neither yet. */
int morph_choice_is_b(int32_t position, int was_b);

#endif
