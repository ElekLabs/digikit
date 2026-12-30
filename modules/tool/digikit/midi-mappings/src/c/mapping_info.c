/* mapping_info: see mapping_info.h. */
#include "mapping_info.h"

#include <dk/core/line_text.h>
#include <dk/core/text.h>
#include <dk/platform/parameters.h>

int mapping_info_name(const dk_midi_mapping *m, const action_list *actions, mapping_info *out)
{
    dk_line_text name = dk_line_text_make(out->name, sizeof out->name);
    if (dk_midi_target_kind(m) == DK_MIDI_STOCK) {
        dk_midi_knob_names names;
        if (dk_midi_names(m, &names) == 0) {
            dk_line_text_add(&name, names.owner);
            dk_line_text_add(&name, name.len ? " " : "");
            dk_line_text_add(&name, names.short_name);
            return 1;
        }
    } else if (dk_midi_target_kind(m) == DK_MIDI_MODULE) {
        dk_param_info_t info;
        if (dk_param_info(m->param, &info) == 0) {
            /* a label of the full size has no NUL */
            char label[sizeof info.label + 1];
            uint32_t n = 0;
            for (; n < sizeof info.label && info.label[n]; n++)
                label[n] = info.label[n];
            label[n] = 0;
            dk_line_text_add(&name, label);
            return 1;
        }
    } else if (dk_midi_target_kind(m) == DK_MIDI_ACTION) {
        const dk_shortcut_entry *action = action_list_find(actions, m->param);
        if (action) {
            dk_line_text_add(&name, action->label);
            return 1;
        }
        dk_line_text_add(&name, "UNKNOWN ACTION");
        return 0;
    }
    dk_line_text_add(&name, "UNKNOWN KNOB");
    return 0;
}

void mapping_info_read(const dk_midi_row *row, const action_list *actions, mapping_info *out)
{
    if (row->state == DK_MIDI_UNKNOWN) {
        dk_text_copy(out->name, sizeof out->name, "UNKNOWN");
        out->state = MAPPING_UNUSABLE;
        return;
    }
    const int named = mapping_info_name(&row->mapping, actions, out);
    const uint32_t kind = dk_midi_target_kind(&row->mapping);
    if (row->state == DK_MIDI_WORKS)
        out->state = MAPPING_WORKS;
    else if (!named && (kind == DK_MIDI_MODULE || kind == DK_MIDI_ACTION))
        out->state = MAPPING_NOT_LOADED;
    else
        out->state = MAPPING_OTHER_MACHINE;
}
