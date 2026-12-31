/* action_picker: see action_picker.h. The rows are the actions in the order of the list, with a heading before each next module. */
#include "action_picker.h"

typedef struct picker_place {
    const dk_midi_action *action; /* NULL for a heading */
    const char *module;
    uint32_t position; /* of the action among the actions */
} picker_place;

/* Walks the rows to `row`; `*rows` receives the number of rows. 0 when there is no such row. */
static int picker_row(const action_picker *p, uint32_t row, picker_place *out, uint32_t *rows)
{
    uint32_t at = 0;
    int found = 0;
    for (uint32_t i = 0; i < p->actions->count; i++) {
        const dk_midi_action *action = &p->actions->entry[i];
        if (i && action->id.module != p->actions->entry[i - 1].id.module) {
            if (at++ == row) {
                *out = (picker_place){0, action->module_name, i};
                found = 1;
            }
        }
        if (at++ == row) {
            *out = (picker_place){action, action->module_name, i};
            found = 1;
        }
    }
    *rows = at;
    return found;
}

/* The source of the first mapping that runs `action`, or NULL. */
static const dk_midi_mapping *source_of(const action_picker *p, const dk_midi_action *action)
{
    for (uint32_t i = 0; i < p->mappings->count; i++) {
        const dk_midi_mapping *m = &p->mappings->row[i].mapping;
        if (dk_midi_target_kind(m) == DK_MIDI_ACTION && m->param.module == action->id.module &&
            m->param.item == action->id.item)
            return m;
    }
    return 0;
}

static void picker_item(void *arg, uint32_t index, dk_detail_list_item *out)
{
    action_picker *p = arg;
    picker_place at;
    uint32_t rows;
    if (!picker_row(p, index, &at, &rows))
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

static void picker_heading(void *arg, uint32_t index, dk_browser_item *out)
{
    const action_picker *p = arg;
    picker_place at;
    uint32_t rows;
    out->header = picker_row(p, index, &at, &rows) && !at.action;
}

static dk_browser_view picker_rows(action_picker *p)
{
    picker_place at;
    uint32_t rows;
    picker_row(p, 0, &at, &rows);
    dk_browser_view view = dk_browser_view_make(0, rows);
    view.arg = p;
    view.item = picker_heading;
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
    const dk_browser_view rows = picker_rows(p);
    const dk_focus_sources sources = dk_focus_sources_make(0, &rows);
    dk_route route;
    dk_focus_route(&p->focus, e, &sources, &route);
    if (!route.handled)
        return PICKER_TAKEN;
    if (route.action == DK_FOCUS_LIST_BACK) {
        p->open = 0;
        return PICKER_CLOSED;
    }
    picker_place at;
    uint32_t count;
    if (route.action != DK_FOCUS_LIST_PICKED || !picker_row(p, (uint32_t)route.arg0, &at, &count) ||
        !at.action)
        return PICKER_TAKEN;
    *picked = at.action->id;
    return PICKER_PICKED;
}

dk_detail_list_view action_picker_view(action_picker *p)
{
    const dk_browser_view rows = picker_rows(p);
    dk_detail_list_view view = {0};
    picker_place at = {0, 0, 0};
    uint32_t count;
    view.cursor = dk_focus_list_selected(&p->focus, p->list, &rows);
    if (picker_row(p, view.cursor, &at, &count))
        view.group = at.module;
    view.count = rows.count;
    view.item_count = p->actions->count;
    view.item_position = at.position;
    view.arg = p;
    view.item = picker_item;
    return view;
}

void action_picker_shown(action_picker *p, uint32_t rows)
{
    dk_focus_list_shown(&p->focus, p->list, rows);
}
