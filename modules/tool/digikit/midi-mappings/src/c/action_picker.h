/* action_picker: the list that LEARN ACTION opens: the actions of the loaded modules under the name of each module, with the source of an action that has one. YES
 * picks the action under the cursor; NO and LEFT close. It draws nothing and saves nothing. */
#ifndef MIDI_ACTION_PICKER_H
#define MIDI_ACTION_PICKER_H
#include <dk/ui/components/detail_list.h>
#include <dk/ui/controls/focus.h>

#include "mapping_list.h"

typedef enum picker_answer {
    PICKER_TAKEN, /* the key moved the cursor, or did nothing */
    PICKER_PICKED,
    PICKER_CLOSED
} picker_answer;

typedef struct action_picker {
    uint8_t open;
    const action_list *actions;
    const mapping_list *mappings; /* for the source of an action */
    dk_focus focus;
    dk_component list;
    /* the texts of the last built row */
    char source[MAPPING_TEXT_BYTES], channel[MAPPING_TEXT_BYTES];
} action_picker;

void action_picker_open(action_picker *p, dk_ui_view *view, const action_list *actions,
                        const mapping_list *mappings);
void action_picker_close(action_picker *p);
/* A key or a turn while the picker is open. PICKER_PICKED: `*picked` is the action. */
picker_answer action_picker_key(action_picker *p, const dk_input_event *e, dk_param_id *picked);
/* The list as it is drawn; `p` must stay while the view is used. */
dk_detail_list_view action_picker_view(action_picker *p);
/* The window of the drawn list. */
void action_picker_shown(action_picker *p, uint32_t rows);

#endif
