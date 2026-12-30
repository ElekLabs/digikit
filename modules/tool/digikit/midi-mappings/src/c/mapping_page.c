/* mapping_page: see mapping_page.h. */
#include "mapping_page.h"

#include <dk/shared/keys.h>

/* a moment without a key: 3 s of the block clock, 1500 a second */
#define IDLE_BLOCKS (3u * 1500u)

uint32_t mapping_page_cursor(mapping_page *p)
{
    const dk_browser_view rows = mapping_rows_browser(&p->rows);
    return dk_focus_list_selected(&p->focus, p->rows_list, &rows);
}

static void move_to(mapping_page *p, uint32_t row)
{
    const dk_browser_view rows = mapping_rows_browser(&p->rows);
    dk_focus_list_select(&p->focus, p->rows_list, &rows, row);
}

/* Learns which mapping the cursor is on. */
static void note_slot(mapping_page *p)
{
    const dk_midi_row *mapping = mapping_rows_at(&p->rows, mapping_page_cursor(p));
    p->slot = mapping ? mapping->slot : MAPPING_SLOTS;
}

/* After the list changed: a kept group that is gone shows all again, and the cursor stays on its mapping, or on the nearest row when that is gone. */
static void follow(mapping_page *p)
{
    /* DELETE of a mapping that went would do nothing without a word: its menu goes with it */
    if (p->menu.open && p->has_target && !mapping_list_has(&p->list, &p->target))
        mapping_menu_close(&p->menu);
    mapping_rows_of(&p->rows, &p->list, p->rows.only);
    if (p->rows.only != MAPPING_ALL_GROUPS && !mapping_rows_count(&p->rows))
        mapping_rows_of(&p->rows, &p->list, MAPPING_ALL_GROUPS);
    const int32_t row = mapping_rows_of_slot(&p->rows, p->slot);
    if (row >= 0)
        move_to(p, (uint32_t)row);
    note_slot(p);
    group_filter_follow(&p->filter, &p->list);
}

/* Takes the mapping under the cursor as the one that a DELETE means. */
static void take_target(mapping_page *p)
{
    const dk_midi_row *row = mapping_rows_at(&p->rows, mapping_page_cursor(p));
    p->has_target = row != 0;
    if (row)
        p->target = *row;
}

/* Shows the group `only`, on its first mapping. */
static void keep_group(mapping_page *p, uint32_t only)
{
    if (only == p->rows.only)
        return;
    mapping_rows_of(&p->rows, &p->list, only);
    move_to(p, 0);
    note_slot(p);
}

void mapping_page_open(mapping_page *p, const mapping_page_effects *fx, dk_ui_view *view)
{
    p->fx = fx;
    p->view = view;
    p->note = MAPPING_REFUSAL_NONE;
    p->used = fx->blocks();
    p->idle = 0;
    p->has_target = 0;
    mapping_menu_close(&p->menu);
    group_filter_close(&p->filter);
    action_picker_close(&p->picker);
    action_list_open(&p->actions, &fx->actions);
    mapping_list_open(&p->list, &fx->source, &p->actions);
    mapping_rows_of(&p->rows, &p->list, MAPPING_ALL_GROUPS);
    dk_focus_init(&p->focus, view);
    p->rows_list = dk_focus_add_list(&p->focus);
    note_slot(p);
}

int mapping_page_poll(mapping_page *p)
{
    int changed = 0;
    if (mapping_list_poll(&p->list)) {
        follow(p);
        changed = 1;
    }
    if (!p->idle && p->fx->blocks() - p->used >= IDLE_BLOCKS) {
        p->idle = 1;
        changed = 1;
    }
    return changed;
}

int mapping_page_is_empty(const mapping_page *p)
{
    return p->list.count == 0;
}

mapping_refusal mapping_page_refusal(const mapping_page *p)
{
    return p->note ? p->note : p->list.failed;
}

int mapping_page_hints(const mapping_page *p)
{
    return p->idle && !p->menu.open && !p->filter.open && !p->picker.open;
}

/* Deletes the mapping that the user chose; the service refuses when its slot holds another one now. */
static void remove_target(mapping_page *p)
{
    if (p->has_target) {
        p->note = mapping_refusal_of(p->fx->remove(&p->target));
        mapping_page_poll(p);
    }
    p->has_target = 0;
}

static mapping_page_answer act(mapping_page *p, mapping_action action)
{
    if (action == MAPPING_ACTION_DELETE) {
        remove_target(p);
    } else if (action == MAPPING_ACTION_LEARN_KNOB) {
        p->note = mapping_refusal_of(p->fx->learn());
        if (!p->note)
            return MAPPING_PAGE_LEARN;
    } else if (action == MAPPING_ACTION_LEARN_ACTION) {
        action_picker_open(&p->picker, p->view, &p->actions, &p->list);
    }
    return MAPPING_PAGE_TAKEN;
}

/* A key while the list of actions has the screen. */
static mapping_page_answer picker_key(mapping_page *p, const dk_input_event *e)
{
    dk_param_id picked;
    if (action_picker_key(&p->picker, e, &picked) != PICKER_PICKED)
        return MAPPING_PAGE_TAKEN;
    const dk_shortcut_entry *action = action_list_find(&p->actions, picked);
    if (!action)
        return MAPPING_PAGE_TAKEN;
    p->note = mapping_refusal_of(p->fx->learn_action(picked, action->label));
    if (p->note)
        return MAPPING_PAGE_TAKEN;
    action_picker_close(&p->picker);
    return MAPPING_PAGE_LEARN;
}

/* A key while the list has the screen. */
static mapping_page_answer list_key(mapping_page *p, const dk_input_event *e)
{
    const int key = e->kind == DK_INPUT_KEY;
    const int down = key && (e->flags & DK_INPUT_FLAG_DOWN);
    const int tap = key && !down && (e->flags & DK_INPUT_FLAG_TAP);
    /* FUNC + NO deletes; the list would take it as NO. It acts on the release and takes the press with it */
    if (key && e->control == DK_KEY_NO && (e->flags & DK_INPUT_FLAG_FUNC) && (down || tap)) {
        /* the mapping of the press: a repeat of the held key does not choose again */
        if (e->flags & DK_INPUT_FLAG_REPEAT)
            return MAPPING_PAGE_TAKEN;
        if (down)
            take_target(p);
        else
            remove_target(p);
        return MAPPING_PAGE_TAKEN;
    }
    /* the panels open on the press; an empty list has no cursor, so these are not left to the list */
    if (down && e->control == DK_KEY_RIGHT && !(e->flags & DK_INPUT_FLAG_FUNC)) {
        take_target(p);
        mapping_menu_open(&p->menu, p->view, p->has_target);
        return MAPPING_PAGE_TAKEN;
    }
    if (down && e->control == DK_KEY_LEFT && !(e->flags & DK_INPUT_FLAG_FUNC)) {
        group_filter_open(&p->filter, p->view, &p->list, p->rows.only);
        return MAPPING_PAGE_TAKEN;
    }
    const dk_browser_view rows = mapping_rows_browser(&p->rows);
    const dk_focus_sources sources = dk_focus_sources_make(0, &rows);
    dk_route route;
    dk_focus_route(&p->focus, e, &sources, &route);
    if (!route.handled)
        return MAPPING_PAGE_PASS;
    if (route.action == DK_FOCUS_LIST_BACK)
        return MAPPING_PAGE_CLOSE;
    note_slot(p);
    return MAPPING_PAGE_TAKEN;
}

mapping_page_answer mapping_page_key(mapping_page *p, const dk_input_event *e)
{
    if (e->kind != DK_INPUT_KEY && e->kind != DK_INPUT_ENCODER)
        return MAPPING_PAGE_PASS;
    p->used = p->fx->blocks();
    p->idle = 0;
    /* the note stays until the next key or turn, not until the release of the key that asked */
    if (e->kind != DK_INPUT_KEY || (e->flags & DK_INPUT_FLAG_DOWN))
        p->note = MAPPING_REFUSAL_NONE;
    if (p->menu.open) {
        mapping_page_poll(p); /* a change that no tick saw yet */
        return p->menu.open ? act(p, mapping_menu_key(&p->menu, e)) : MAPPING_PAGE_TAKEN;
    }
    if (p->filter.open) {
        if (group_filter_key(&p->filter, e))
            keep_group(p, group_filter_group(&p->filter));
        return MAPPING_PAGE_TAKEN;
    }
    if (p->picker.open)
        return picker_key(p, e);
    return list_key(p, e);
}
