/* query_names: the names in the replies of the Workbench queries. */
#ifndef MIDI_QUERY_NAMES_H
#define MIDI_QUERY_NAMES_H
#include <stdint.h>

#include "action_list.h"

/* The actions, read anew for each query that names one: a scratch list, not a state. */
const action_list *query_actions(void);
/* A name into a text field of a reply; returns its length. */
uint32_t query_text(char *out, uint32_t capacity, const char *name);

#endif
