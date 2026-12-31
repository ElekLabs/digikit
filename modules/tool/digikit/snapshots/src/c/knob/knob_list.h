/* knob_list: at most 48 knobs, each a parameter on a track, kept in groups of one track and module. A snapshot is such a list; so is the way back, which also
   holds the value from before. */
#ifndef DK_SNAPSHOTS_KNOB_LIST_H
#define DK_SNAPSHOTS_KNOB_LIST_H
#include <dk/platform/parameters.h>
#include <stdint.h>

#define KNOB_LIST_MAX 48

typedef struct knob {
    dk_param_id id;
    uint8_t track;
    int16_t target; /* raw: what the snapshot sets, so in the way back what we wrote */
    int16_t before; /* the way back: the value from before us */
} knob;

typedef struct knob_list {
    uint8_t count;
    knob knobs[KNOB_LIST_MAX];
} knob_list;

void knob_list_clear(knob_list *list);
/* The place of the knob, or -1. */
int knob_list_find(const knob_list *list, dk_param_id id, uint8_t track);
/* Puts the knob in the place of the same one, or adds it to its group; -1 and no change when the list is full. */
int knob_list_put(knob_list *list, const knob *one);
/* Takes the knob at `at` out; nothing for a place that there is not. */
void knob_list_remove(knob_list *list, int at);
void knob_list_remove_track(knob_list *list, uint8_t track);

#endif
