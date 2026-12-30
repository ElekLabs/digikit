/* action_picker: see action_picker.h. The rows are the actions in the order of the list, with a heading before each next module. */
#include "action_picker.h"

typedef struct place {
    const dk_shortcut_entry *action; /* NULL for a heading */
    const char *module;
    uint32_t position; /* of the action among the actions */
} place;

/* Walks the rows to `row`; `*rows` receives the number of rows. 0 when there is no such row. */
static int find_row(const action_picker *p, uint32_t row, place *out, uint32_t *rows)
{
    uint32_t at = 0;
    int found = 0;
    for (uint32_t i = 0; i < p->actions->count; i++) {
        const dk_shortcut_entry *action = &p->actions->entry[i];
        if (i && action->module != p->actions->entry[i - 1].module) {
            if (at++ == row) {
                *out = (place){0, action->module_name, i};
                found = 1;
            }
        }
        if (at++ == row) {
            *out = (place){action, action->module_name, i};
            found = 1;
        }
    }
    *rows = at;
    return found;
}

/* The source of the first mapping that runs `action`, or NULL. */
static const dk_midi_mapping *source_of(const action_picker *p, const dk_shortcut_entry *action)
{
    for (uint32_t i = 0; i < p->mappings->count; i++) {
        const dk_midi_mapping *m = &p->mappings->row[i].mapping;
        if (dk_midi_target_kind(m) == DK_MIDI_ACTION && m->param.module == action->module &&
            m->param.item == action->action)
            return m;
    }
    return 0;
}

static void item(void *arg, uint32_t index, dk_detail_list_item *out)
{
    action_picker *p = arg;
    place at;
    uint32_t rows;
    if (!find_row(p, index, &at, &rows))
        return;
    if (!at.action) {
        out->name = at.module;
        out->header = 1;
        return;
    }
    out->name = at.action->label;
    const dk_midi_mapping *m = source_of(p, at.action);
    if (m) {
        mapping_text_source(p->source, m);
        mapping_text_channel(p->channel, m);
        out->value = p->source;
        out->right = p->channel;
    }
}

static void heading(void *arg, uint32_t index, dk_browser_item *out)
{
    const action_picker *p = arg;
    place at;
    uint32_t rows;
    out->header = find_row(p, index, &at, &rows) && !at.action;
}

static dk_browser_view rows_of(action_picker *p)
{
    place at;
    uint32_t rows;
    find_row(p, 0, &at, &rows);
    dk_browser_view view = dk_browser_view_make(0, rows);
    view.arg = p;
    view.item = heading;
    return view;
}

void action_picker_open(action_picker *p, dk_ui_view *view, const action_list *actions,
                        const mapping_list *mappings)
{
    p->open = 1;
    p->actions = actions;
    p->mappings = mappings;
    dk_focus_init(&p->focus, view);
    p->list = dk_focus_add_list(&p->focus);
}

void action_picker_close(action_picker *p)
{
    p->open = 0;
}

picker_answer action_picker_key(action_picker *p, const dk_input_event *e, dk_param_id *picked)
{
    if (e->kind == DK_INPUT_KEY && e->control == DK_KEY_LEFT && (e->flags & DK_INPUT_FLAG_DOWN)) {
        p->open = 0;
        return PICKER_CLOSED;
    }
    const dk_browser_view rows = rows_of(p);
    const dk_focus_sources sources = dk_focus_sources_make(0, &rows);
    dk_route route;
    dk_focus_route(&p->focus, e, &sources, &route);
    if (!route.handled)
        return PICKER_TAKEN;
    if (route.action == DK_FOCUS_LIST_BACK) {
        p->open = 0;
        return PICKER_CLOSED;
    }
    place at;
    uint32_t count;
    if (route.action != DK_FOCUS_LIST_PICKED || !find_row(p, (uint32_t)route.arg0, &at, &count) ||
        !at.action)
        return PICKER_TAKEN;
    *picked = (dk_param_id){at.action->module, at.action->action};
    return PICKER_PICKED;
}

dk_detail_list_view action_picker_view(action_picker *p)
{
    const dk_browser_view rows = rows_of(p);
    dk_detail_list_view view = {0};
    place at = {0, 0, 0};
    uint32_t count;
    view.cursor = dk_focus_list_selected(&p->focus, p->list, &rows);
    if (find_row(p, view.cursor, &at, &count))
        view.group = at.module;
    view.count = rows.count;
    view.item_count = p->actions->count;
    view.item_position = at.position;
    view.arg = p;
    view.item = item;
    return view;
}

void action_picker_shown(action_picker *p, uint32_t rows)
{
    dk_focus_list_shown(&p->focus, p->list, rows);
}
