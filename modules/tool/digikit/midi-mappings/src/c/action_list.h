/* action_list: the actions of the loaded modules as the midi service lists them from the core's list (dk_midi_actions). It reads when it opens and when the service
 * says that a list changed. The names are kept in capitals. Where the entries come from is the source that the caller passes in. */
#ifndef MIDI_ACTION_LIST_H
#define MIDI_ACTION_LIST_H
#include <dk/platform/midi.h>
#include <dk/shared/limits.h>

/* the most actions that the list holds, as the Shortcut Manager's */
#define ACTION_SLOTS DK_MAX_SHORTCUT_ACTIONS

/* dk_midi_revision and dk_midi_actions. */
typedef struct action_source {
    uint32_t (*revision)(void);
    int32_t (*list)(uint32_t first, void *out, uint32_t max);
} action_source;

typedef struct action_list {
    const action_source *source;
    uint32_t revision; /* of the last read */
    uint32_t count;
    dk_midi_action entry[ACTION_SLOTS];
} action_list;

/* An empty list of `source`; reads it. */
void action_list_open(action_list *l, const action_source *source);
/* Reads the list again when its revision changed. 1 when it was read. */
int action_list_poll(action_list *l);
/* The entry of the action `id`, or NULL when its module is not loaded. */
const dk_midi_action *action_list_find(const action_list *l, dk_param_id id);
/* The name of the module `module`, or NULL when it has no action here. */
const char *action_list_module(const action_list *l, uint32_t module);

#endif
