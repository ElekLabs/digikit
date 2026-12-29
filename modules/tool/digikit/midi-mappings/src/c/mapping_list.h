/* mapping_list: the mappings as the service lists them, in the order of the list on the screen: by track, the FX track after the tracks and unusable records last, and by
 * slot in a track. It reads again when the service says that the list can be different. Where the rows come from is the source that the caller passes in. */
#ifndef MIDI_MAPPING_LIST_H
#define MIDI_MAPPING_LIST_H
#include "mapping_text.h"

#define MAPPING_SLOTS 64
/* every group that a list can have: the tracks of a 5-bit field and the unusable records */
#define MAPPING_GROUPS 33

/* dk_midi_revision and dk_midi_list. */
typedef struct mapping_source {
    uint32_t (*revision)(void);
    int32_t (*list)(uint32_t first, void *out, uint32_t max);
} mapping_source;

typedef struct mapping_list {
    const mapping_source *source;
    uint32_t revision;
    uint8_t unread; /* the list was not read yet, or the last read failed */
    uint32_t count;
    dk_midi_row row[MAPPING_SLOTS];
} mapping_list;

/* An unread list of `source`; reads it. */
void mapping_list_open(mapping_list *l, const mapping_source *source);
/* Reads the list again when it can be different. 1 when it was read. A failed read leaves the list as it was. */
int mapping_list_poll(mapping_list *l);
/* The groups that have mappings, in the order of the list. Returns their number; `out` holds MAPPING_GROUPS. */
uint32_t mapping_list_groups(const mapping_list *l, uint32_t *out);

#endif
