/* mapping_refusal: why the service did not do a thing, by its status: the one rule for the screens of the device and the Workbench queries. No firmware call. */
#ifndef MIDI_MAPPING_REFUSAL_H
#define MIDI_MAPPING_REFUSAL_H
#include <stdint.h>

/* The numbers are those of the enum `Refusal` of workbench/midi_mappings.proto, which mapping_queries.c checks. */
typedef enum mapping_refusal {
    MAPPING_REFUSAL_NONE = 0,
    MAPPING_REFUSAL_NO_PAGE = 1,
    MAPPING_REFUSAL_TRACK = 2,
    MAPPING_REFUSAL_NO_PARAMETER = 3,
    MAPPING_REFUSAL_UNMAPPABLE = 4,
    MAPPING_REFUSAL_LIST_FULL = 5,
    MAPPING_REFUSAL_NO_PROJECT = 6,
    MAPPING_REFUSAL_BUSY = 7,
    MAPPING_REFUSAL_UPDATE_DIGIKIT = 8,
    MAPPING_REFUSAL_NOT_SAVED = 9,
    MAPPING_REFUSAL_CHANGED = 10, /* the slot holds a different mapping now */
    MAPPING_REFUSAL_EXISTS = 11,  /* another mapping has the control and knob */
    MAPPING_REFUSAL_SOURCE = 12   /* no mapping can have this control */
} mapping_refusal;

/* The reason of a status; MAPPING_REFUSAL_NONE for 0 and above. */
mapping_refusal mapping_refusal_of(int32_t status);
/* The words of a reason on the screen. */
const char *mapping_refusal_text(mapping_refusal refusal);

#endif
