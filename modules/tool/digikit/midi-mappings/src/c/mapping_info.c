/* mapping_info: see mapping_info.h. */
#include "mapping_info.h"

#include <dk/core/text.h>
#include <dk/platform/parameters.h>

int mapping_info_name(const dk_midi_mapping *m, mapping_info *out)
{
    out->owner[0] = 0;
    if (dk_midi_target_kind(m) == DK_MIDI_STOCK) {
        dk_midi_knob_names names;
        if (dk_midi_names(m, &names) == 0) {
            dk_text_copy(out->name, sizeof out->name, names.name);
            dk_text_copy(out->owner, sizeof out->owner, names.owner);
            return 1;
        }
    } else if (dk_midi_target_kind(m) == DK_MIDI_MODULE) {
        dk_param_info_t info;
        if (dk_param_info(m->param, &info) == 0) {
            /* a label of the full size has no NUL */
            uint32_t n = 0;
            for (; n < sizeof info.label && n + 1 < sizeof out->name && info.label[n]; n++)
                out->name[n] = info.label[n];
            out->name[n] = 0;
            return 1;
        }
    }
    dk_text_copy(out->name, sizeof out->name, "UNKNOWN KNOB");
    return 0;
}

void mapping_info_read(const dk_midi_row *row, mapping_info *out)
{
    if (row->state == DK_MIDI_UNKNOWN) {
        dk_text_copy(out->name, sizeof out->name, "UNKNOWN");
        out->owner[0] = 0;
        out->state = MAPPING_UNUSABLE;
        return;
    }
    const int named = mapping_info_name(&row->mapping, out);
    if (row->state == DK_MIDI_WORKS)
        out->state = MAPPING_WORKS;
    else if (!named && dk_midi_target_kind(&row->mapping) == DK_MIDI_MODULE)
        out->state = MAPPING_NOT_LOADED;
    else
        out->state = MAPPING_OTHER_MACHINE;
}
