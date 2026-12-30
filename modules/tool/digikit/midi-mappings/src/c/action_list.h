/* action_list: the actions of the loaded modules as the shortcuts service lists them (dk_shortcuts_list): the same list, labels and module names as the shortcut
 * manager shows. It reads when it opens and when the service says that the list changed. Where the entries come from is the source that the caller passes in. */
#ifndef MIDI_ACTION_LIST_H
#define MIDI_ACTION_LIST_H
#include <dk/platform/parameters.h>
#include <dk/platform/shortcuts.h>

/* dk_shortcuts_revision and dk_shortcuts_list. */
typedef struct action_source {
    uint32_t (*revision)(void);
    int32_t (*list)(uint32_t first, void *out, uint32_t max);
} action_source;

typedef struct action_list {
    const action_source *source;
    uint32_t revision; /* of the last read */
    uint32_t count;
    dk_shortcut_entry entry[DK_MAX_SHORTCUT_ACTIONS];
} action_list;

/* An empty list of `source`; reads it. */
void action_list_open(action_list *l, const action_source *source);
/* Reads the list again when its revision changed. 1 when it was read. */
int action_list_poll(action_list *l);
/* The entry of the action `id`, or NULL when its module is not loaded. */
const dk_shortcut_entry *action_list_find(const action_list *l, dk_param_id id);
/* The name of the module `module`, or NULL when it has no action here. */
const char *action_list_module(const action_list *l, uint32_t module);

#endif
