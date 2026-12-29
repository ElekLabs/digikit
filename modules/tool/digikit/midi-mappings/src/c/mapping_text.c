/* mapping_text: see mapping_text.h. */
#include "mapping_text.h"

#include <dk/core/text.h>

/* `word`, a space and `number`. */
static void numbered(char out[MAPPING_TEXT_BYTES], const char *word, uint32_t number)
{
    char digits[11];
    dk_text_utoa(digits, number);
    dk_text_cat(out, MAPPING_TEXT_BYTES, word, digits);
}

uint32_t mapping_group(const dk_midi_row *row)
{
    return row->state == DK_MIDI_UNKNOWN ? MAPPING_GROUP_UNKNOWN : dk_midi_track(&row->mapping);
}

void mapping_text_group(char out[MAPPING_TEXT_BYTES], uint32_t group)
{
    if (group < MAPPING_GROUP_FX)
        numbered(out, "TRACK ", group + 1);
    else
        dk_text_copy(out, MAPPING_TEXT_BYTES, group == MAPPING_GROUP_FX ? "FX" : "UNKNOWN");
}

void mapping_text_source(char out[MAPPING_TEXT_BYTES], const dk_midi_mapping *m)
{
    if (dk_midi_source_kind(m) == DK_MIDI_CC)
        numbered(out, "CC ", m->number);
    else
        out[0] = 0;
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
