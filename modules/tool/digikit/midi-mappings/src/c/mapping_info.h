/* mapping_info: what one mapping is about, for a screen or a query: the name of its knob and its state. The names are asked here and nowhere else: the firmware's own for a
 * knob of the firmware (dk_midi_names: what it is part of and its short name, such as FILTER FREQ), the module's for a knob of a module (dk_param_info), which has one
 * only while the module is loaded, and the label of an action from the list of actions. It keeps nothing. */
#ifndef MIDI_MAPPING_INFO_H
#define MIDI_MAPPING_INFO_H
#include <dk/platform/midi.h>

#include "action_list.h"

#define MAPPING_NAME_BYTES 32

/* The state of a mapping. The numbers are those of the enum `State` of workbench/midi_mappings.proto, which mapping_queries.c checks. */
typedef enum mapping_state {
    MAPPING_WORKS = 0,
    MAPPING_NOT_LOADED = 1,    /* the module of the knob is not loaded */
    MAPPING_OTHER_MACHINE = 2, /* the track has a different machine now */
    MAPPING_UNUSABLE = 3       /* a record that this version cannot use */
} mapping_state;

typedef struct mapping_info {
    char name[MAPPING_NAME_BYTES]; /* the knob's name in capitals; never empty */
    mapping_state state;
} mapping_info;

/* The names of the knob or action of `m`. 1 when it has them; else `name` says that it is not known. The state is left as it was. */
int mapping_info_name(const dk_midi_mapping *m, const action_list *actions, mapping_info *out);
/* Names and state of the listed mapping `row`. */
void mapping_info_read(const dk_midi_row *row, const action_list *actions, mapping_info *out);

#endif
