/* mapping_text: see mapping_text.h. */
#include "mapping_text.h"

#include <dk/core/text.h>
#include <dk/platform/parameters.h>

/* `word`, a space and `number`. */
static void numbered(char out[MAPPING_TEXT_BYTES], const char *word, uint32_t number)
{
    char digits[11];
    dk_text_utoa(digits, number);
    dk_text_cat(out, MAPPING_TEXT_BYTES, word, digits);
}

uint32_t mapping_group(const dk_midi_row *row)
{
    if (row->state == DK_MIDI_UNKNOWN)
        return MAPPING_GROUP_UNKNOWN;
    const uint32_t kind = dk_midi_target_kind(&row->mapping);
    /* a setting of a module is on no track: it stands with the actions of its module */
    dk_param_info_t info;
    if (kind == DK_MIDI_ACTION ||
        (kind == DK_MIDI_MODULE && dk_param_info(row->mapping.param, &info) == 0 &&
         info.scope == DK_PARAM_SCOPE_MODULE))
        return row->mapping.param.module;
    return dk_midi_track(&row->mapping);
}

void mapping_text_group(char out[MAPPING_TEXT_BYTES], uint32_t group, const action_list *actions)
{
    if (group < MAPPING_GROUP_FX) {
        numbered(out, "TRACK ", group + 1);
        return;
    }
    const char *name = group == MAPPING_GROUP_FX        ? "FX"
                       : group == MAPPING_GROUP_UNKNOWN ? "UNKNOWN"
                                                        : action_list_module(actions, group);
    dk_text_copy(out, MAPPING_TEXT_BYTES, name ? name : "NOT LOADED");
}

void mapping_text_source(char out[MAPPING_TEXT_BYTES], const dk_midi_mapping *m)
{
    /* the instrument's names: note 60 is C5 */
    static const char note[12][3] = {"C",  "C#", "D",  "D#", "E",  "F",
                                     "F#", "G",  "G#", "A",  "A#", "B"};
    const uint32_t kind = dk_midi_source_kind(m);
    if (kind == DK_MIDI_CC) {
        numbered(out, "CC ", m->number);
    } else if (kind == DK_MIDI_NRPN) {
        char low[11];
        numbered(out, "NRPN ", m->number >> 7);
        dk_text_utoa(low, m->number & 0x7fu);
        dk_text_cat(out, MAPPING_TEXT_BYTES, out, ":");
        dk_text_cat(out, MAPPING_TEXT_BYTES, out, low);
    } else if (kind == DK_MIDI_NOTE) {
        char name[MAPPING_TEXT_BYTES];
        dk_text_cat(name, sizeof name, "NOTE ", note[m->number % 12]);
        char octave[11];
        dk_text_utoa(octave, m->number / 12);
        dk_text_cat(out, MAPPING_TEXT_BYTES, name, octave);
    } else {
        out[0] = 0;
    }
}

void mapping_text_channel(char out[MAPPING_TEXT_BYTES], const dk_midi_mapping *m)
{
    numbered(out, "CHAN ", dk_midi_channel(m) + 1);
}

const char *mapping_text_state(mapping_state state)
{
    static const char *const words[] = {
        [MAPPING_NOT_LOADED] = "MODULE NOT LOADED",
        [MAPPING_OTHER_MACHINE] = "OTHER MACHINE",
        [MAPPING_UNUSABLE] = "CANNOT BE USED",
    };
    return words[state];
}
