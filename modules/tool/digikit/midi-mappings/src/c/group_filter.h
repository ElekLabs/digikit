/* group_filter: the panel that LEFT opens on the list: ALL, then the groups of the list. It follows the list while it is open. The choice is the page's to keep. */
#ifndef MIDI_GROUP_FILTER_H
#define MIDI_GROUP_FILTER_H
#include "mapping_rows.h"
#include "panel_cursor.h"

#define GROUP_FILTER_MAX (MAPPING_GROUPS + 1)

typedef struct group_filter {
    uint8_t open;
    uint32_t count;
    uint32_t group[GROUP_FILTER_MAX]; /* of each entry; entry 0 is ALL */
    panel_cursor cursor;
} group_filter;

/* Opens the panel for the groups of `list`, with the cursor on `group`. It stays closed when the list has fewer than two groups. */
void group_filter_open(group_filter *f, dk_ui_view *view, const mapping_list *list, uint32_t group);
void group_filter_close(group_filter *f);
/* The list changed: the cursor stays on its group, or goes to ALL when the group is gone. The panel closes when there are fewer than two groups. */
void group_filter_follow(group_filter *f, const mapping_list *list);
/* A key or a turn while the panel is open. 1 when the user chose the group under the cursor: YES or RIGHT. NO and LEFT close it with no choice. */
int group_filter_key(group_filter *f, const dk_input_event *e);
/* The group under the cursor. */
uint32_t group_filter_group(group_filter *f);
/* The text of entry `index`: "ALL" or the name of its group. */
void group_filter_text(const group_filter *f, uint32_t index, const action_list *actions,
                       char out[MAPPING_TEXT_BYTES]);

#endif
