/* knob_list: knobs, each a parameter on a track, kept in groups of one track and module. A snapshot is such a list (at most 48); so is the way back, which also
   holds the value from before (48, and 96 while MORPH is on). */
#ifndef DK_SNAPSHOTS_KNOB_LIST_H
#define DK_SNAPSHOTS_KNOB_LIST_H
#include <dk/platform/parameters.h>
#include <stdint.h>

#define SNAPSHOT_KNOBS 48                  /* what a snapshot holds */
#define KNOB_LIST_MAX (2 * SNAPSHOT_KNOBS) /* the knobs of A and of B */

typedef struct knob {
    dk_param_id id;
    uint8_t track;
    int16_t target; /* raw: what the snapshot sets, so in the way back what we wrote */
    int16_t before; /* the way back: the value from before us */
    uint8_t left;   /* the way back under MORPH: the hand turned it, and MORPH writes it no more */
} knob;

typedef struct knob_list {
    uint8_t count;
    knob knobs[KNOB_LIST_MAX];
} knob_list;

void knob_list_clear(knob_list *list);
/* The order in which lists are walked together: by track, module and item. Negative, 0 for the same knob, or positive. */
int knob_order(const knob *a, const knob *b);
/* Puts the list in that order. The knobs of a group stay together. */
void knob_list_sort(knob_list *list);
/* Adds a knob that the caller knows is not in the list, at its end; -1 and no change when the list holds `max`. */
int knob_list_append(knob_list *list, const knob *one, int max);
/* The place of the knob, or -1. */
int knob_list_find(const knob_list *list, dk_param_id id, uint8_t track);
/* Puts the knob in the place of the same one, or adds it to its group; -1 and no change when the list holds `max`. */
int knob_list_put(knob_list *list, const knob *one, int max);
/* Takes the knob at `at` out; nothing for a place that there is not. */
void knob_list_remove(knob_list *list, int at);
void knob_list_remove_track(knob_list *list, uint8_t track);

#endif
