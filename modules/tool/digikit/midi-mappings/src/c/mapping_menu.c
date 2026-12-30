/* mapping_menu: see mapping_menu.h. */
#include "mapping_menu.h"

static void add(mapping_menu *m, const char *item, mapping_action action)
{
    m->item[m->count] = item;
    m->action[m->count++] = action;
}

void mapping_menu_open(mapping_menu *m, dk_ui_view *view, int has_mapping)
{
    m->count = 0;
    add(m, "LEARN KNOB", MAPPING_ACTION_LEARN_KNOB);
    add(m, "LEARN ACTION", MAPPING_ACTION_LEARN_ACTION);
    if (has_mapping)
        add(m, "DELETE", MAPPING_ACTION_DELETE);
    m->open = 1;
    panel_cursor_open(&m->cursor, view, m->count, 0);
}

void mapping_menu_close(mapping_menu *m)
{
    m->open = 0;
}

mapping_action mapping_menu_key(mapping_menu *m, const dk_input_event *e)
{
    const panel_answer answer = panel_cursor_key(&m->cursor, e);
    if (answer == PANEL_BACK || answer == PANEL_LEFT)
        m->open = 0;
    if (answer != PANEL_PICKED)
        return MAPPING_ACTION_NONE;
    m->open = 0;
    return m->action[panel_cursor_at(&m->cursor)];
}
