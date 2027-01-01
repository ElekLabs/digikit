/* mapping_text: the short texts of a mapping on the screen of the device. No firmware state: each call reads what it is given. */
#ifndef MIDI_MAPPING_TEXT_H
#define MIDI_MAPPING_TEXT_H
#include "action_list.h"
#include "mapping_info.h"
#include <dk/shared/tracks.h>

#define MAPPING_TEXT_BYTES DK_MIDI_MODULE_BYTES

/* The group of a mapping in the list: for a knob its track from 0 (MAPPING_GROUP_FX is the FX track); for an action the id of its module, which is no track number; or
 * MAPPING_GROUP_UNKNOWN for a record that cannot be used. The groups come in this order: tracks, FX, modules, unknown. */
#define MAPPING_GROUP_FX DK_TRACK_FX
#define MAPPING_GROUP_UNKNOWN 0xfffffffeu
uint32_t mapping_group(const dk_midi_row *row);

/* "TRACK 3", "FX", the name of a module or "UNKNOWN"; "NOT LOADED" for a module that `actions` does not list. */
void mapping_text_group(char out[MAPPING_TEXT_BYTES], uint32_t group, const action_list *actions);
/* "CC 74", "NRPN 1:20" or "NOTE C5"; empty for a source that this version does not know. */
void mapping_text_source(char out[MAPPING_TEXT_BYTES], const dk_midi_mapping *m);
/* "CHAN 1". */
void mapping_text_channel(char out[MAPPING_TEXT_BYTES], const dk_midi_mapping *m);
/* What the opened row says of a state, or NULL when the mapping works. */
const char *mapping_text_state(mapping_state state);

#endif
