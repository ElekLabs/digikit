/* mapping_list: the mappings as the service lists them, in the order of the list on the screen: by group (see mapping_text.h) and by
 * slot in a group. It reads when it opens and when the service says that the list can be different. A failed read keeps the rows and says why. Where the rows come from
 * is the source that the caller passes in. */
#ifndef MIDI_MAPPING_LIST_H
#define MIDI_MAPPING_LIST_H
#include <dk/platform/midi.h>

#include "mapping_refusal.h"
#include "mapping_text.h"

#define MAPPING_SLOTS 64
/* every group that a list can have: one for each mapping */
#define MAPPING_GROUPS MAPPING_SLOTS

/* dk_midi_revision and dk_midi_list. A list that fails writes no row. */
typedef struct mapping_source {
    uint32_t (*revision)(void);
    int32_t (*list)(uint32_t first, void *out, uint32_t max);
} mapping_source;

typedef struct mapping_list {
    const mapping_source *source;
    action_list *actions;   /* the names of the actions and their modules */
    uint32_t revision;      /* of the last read */
    mapping_refusal failed; /* why the last read failed */
    uint32_t count;
    dk_midi_row row[MAPPING_SLOTS];
} mapping_list;

/* An empty list of `source`; reads it. `actions` is open and stays while the list is used. */
void mapping_list_open(mapping_list *l, const mapping_source *source, action_list *actions);
/* Reads the list again when its revision or the actions changed. 1 when it was read, with or without success. */
int mapping_list_poll(mapping_list *l);
/* 1 when the slot of `seen` still lists its record. For the display alone: a write names `seen`, and the service compares. */
int mapping_list_has(const mapping_list *l, const dk_midi_row *seen);
/* The groups that have mappings, in the order of the list. Returns their number; `out` holds MAPPING_GROUPS. */
uint32_t mapping_list_groups(const mapping_list *l, uint32_t *out);

#endif
