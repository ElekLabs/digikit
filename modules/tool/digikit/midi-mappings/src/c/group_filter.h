/* group_filter: the panel that LEFT opens on the list: ALL, then the groups of the list. The choice is the page's to keep. */
#ifndef MIDI_GROUP_FILTER_H
#define MIDI_GROUP_FILTER_H
#include "mapping_rows.h"
#include "panel_cursor.h"

#define GROUP_FILTER_MAX (MAPPING_GROUPS + 1)

typedef struct group_filter {
    uint8_t open;
    uint32_t count;
    uint32_t group[GROUP_FILTER_MAX]; /* MAPPING_ALL_GROUPS first */
    char text[GROUP_FILTER_MAX][MAPPING_TEXT_BYTES];
    const char *item[GROUP_FILTER_MAX];
    panel_cursor cursor;
} group_filter;

/* Opens the panel for the groups of `list`, with the cursor on `group`. It stays closed when the list has fewer than two groups. 1 when it opened. */
int group_filter_open(group_filter *f, dk_ui_view *view, const mapping_list *list, uint32_t group);
void group_filter_close(group_filter *f);
/* A key or a turn while the panel is open. 1 when the user chose the group under the cursor: YES or RIGHT. NO and LEFT close it with no choice. */
int group_filter_key(group_filter *f, const dk_input_event *e);
/* The group under the cursor. */
uint32_t group_filter_group(group_filter *f);

#endif
