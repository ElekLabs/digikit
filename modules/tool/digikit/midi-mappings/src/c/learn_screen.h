/* learn_screen: the header of LEARN drawn over the title rows of the page below it: the icon, the words and the step squares (the plain title bar and the step squares of
 * the catalogue). It only draws. */
#ifndef MIDI_LEARN_SCREEN_H
#define MIDI_LEARN_SCREEN_H
#include <dk/ui/ui.h>

#include "learn_steps.h"

void learn_screen_draw(const dk_canvas *c, const learn_header *header);

#endif
