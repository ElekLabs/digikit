/* mapping_menu: the panel that RIGHT opens on the list: what can be done now. */
#ifndef MIDI_MAPPING_MENU_H
#define MIDI_MAPPING_MENU_H
#include "panel_cursor.h"

typedef enum mapping_action {
    MAPPING_ACTION_NONE = 0,
    MAPPING_ACTION_LEARN_KNOB,
    MAPPING_ACTION_LEARN_ACTION,
    MAPPING_ACTION_DELETE
} mapping_action;

#define MAPPING_MENU_MAX 3

typedef struct mapping_menu {
    uint8_t open;
    uint32_t count;
    const char *item[MAPPING_MENU_MAX];
    mapping_action action[MAPPING_MENU_MAX];
    panel_cursor cursor;
} mapping_menu;

/* Opens the menu: LEARN KNOB, LEARN ACTION, and DELETE when the cursor of the list is on a mapping (`has_mapping`). */
void mapping_menu_open(mapping_menu *m, dk_ui_view *view, int has_mapping);
void mapping_menu_close(mapping_menu *m);
/* A key or a turn while the menu is open: the chosen action, which closes the menu, or MAPPING_ACTION_NONE. NO and LEFT close the menu. */
mapping_action mapping_menu_key(mapping_menu *m, const dk_input_event *e);

#endif
