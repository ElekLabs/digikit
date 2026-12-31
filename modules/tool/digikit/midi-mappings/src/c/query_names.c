/* query_names: see query_names.h. */
#include "query_names.h"

#include <dk/core/text.h>
#include <dk/platform/midi.h>

static const action_source source = {.revision = dk_midi_revision, .list = dk_midi_actions};
static action_list actions;

const action_list *query_actions(void)
{
    action_list_open(&actions, &source);
    return &actions;
}

uint32_t query_text(char *out, uint32_t capacity, const char *name)
{
    dk_text_copy(out, capacity, name);
    return dk_text_len(out);
}
