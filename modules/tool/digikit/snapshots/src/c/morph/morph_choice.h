/* morph_choice: whether a knob is a choice (a list or a picker), as the parameter directory says. The one place that the module asks. */
#ifndef DK_SNAPSHOTS_MORPH_CHOICE_H
#define DK_SNAPSHOTS_MORPH_CHOICE_H
#include "../device/calls.h"

int morph_is_choice(const snapshots_calls *calls, dk_param_id id);

#endif
