/* mapping_text: the short texts of a mapping on the screen of the device. No firmware state: each call reads what it is given. */
#ifndef MIDI_MAPPING_TEXT_H
#define MIDI_MAPPING_TEXT_H
#include "mapping_info.h"

#define MAPPING_TEXT_BYTES 16

/* The group of a mapping in the list: its track from 0 (16 is the FX track), or MAPPING_GROUP_UNKNOWN for a record that cannot be used. */
#define MAPPING_GROUP_FX 16u
#define MAPPING_GROUP_UNKNOWN 32u
uint32_t mapping_group(const dk_midi_row *row);

/* "TRACK 3", "FX" or "UNKNOWN". */
void mapping_text_group(char out[MAPPING_TEXT_BYTES], uint32_t group);
/* "CC 74"; empty for a source that this version does not know. */
void mapping_text_source(char out[MAPPING_TEXT_BYTES], const dk_midi_mapping *m);
/* "CHAN 1". */
void mapping_text_channel(char out[MAPPING_TEXT_BYTES], const dk_midi_mapping *m);
/* What the opened row says of a state, or NULL when the mapping works. */
const char *mapping_text_state(mapping_state state);

#endif
