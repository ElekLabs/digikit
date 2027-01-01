/* knob_text: what the list of an opened snapshot says of one knob: its name, the value that the snapshot sets, and why it is not there now. */
#ifndef DK_SNAPSHOTS_KNOB_TEXT_H
#define DK_SNAPSHOTS_KNOB_TEXT_H
#include "../device/calls.h"
#include "../knob/knob_list.h"

#define KNOB_NAME_BYTES 33
#define KNOB_VALUE_BYTES 12

typedef struct knob_text {
    char name[KNOB_NAME_BYTES];   /* the label of the knob in capitals */
    char value[KNOB_VALUE_BYTES]; /* in knob steps */
    const char *state;            /* 0 for a knob that is there */
} knob_text;

void knob_text_of(const snapshots_calls *calls, const knob *one, knob_text *out);

#endif
