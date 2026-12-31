/* mapping_page: the state of the page: the list and its cursor, the group that the filter keeps, the open panel, and the note of a thing that was not done. It decides
 * what each key does and draws nothing. Where the mappings come from and what it changes are the effects that the caller passes in, so no call of the service is in this
 * file. Every verb is safe to repeat. */
#ifndef MIDI_MAPPING_PAGE_H
#define MIDI_MAPPING_PAGE_H
#include "action_picker.h"
#include "group_filter.h"
#include "mapping_menu.h"
#include "mapping_refusal.h"

typedef struct mapping_page_effects {
    mapping_source source;
    int32_t (*remove)(const dk_midi_row *seen); /* dk_midi_delete */
    int32_t (*learn)(void);                     /* starts LEARN: 0 or a negative status */
    action_source actions;
    /* starts LEARN for the action `id`, which the header names `label`: 0 or a negative status */
    int32_t (*learn_action)(dk_param_id id, const char *label);
    uint32_t (*blocks)(void); /* dk_time_blocks */
} mapping_page_effects;

typedef enum mapping_page_answer {
    MAPPING_PAGE_PASS,  /* the key is not the page's */
    MAPPING_PAGE_TAKEN, /* the page used it */
    MAPPING_PAGE_CLOSE, /* NO on the list */
    MAPPING_PAGE_LEARN  /* LEARN is on: the page gives the screen to the firmware */
} mapping_page_answer;

typedef struct mapping_page {
    const mapping_page_effects *fx;
    dk_ui_view *view;
    mapping_list list;
    mapping_rows rows; /* the rows of the list, all of them or the kept group */
    uint32_t slot;     /* of the mapping under the cursor; MAPPING_SLOTS for none */
    dk_focus focus;    /* the cursor of the rows */
    dk_component rows_list;
    mapping_menu menu;
    group_filter filter;
    action_list actions;
    action_picker picker;
    dk_midi_row
        target; /* the row that a DELETE in progress means: taken at the press or when the menu opens */
    uint8_t has_target;
    mapping_refusal note; /* why the last thing was not done, until the next key */
    uint32_t used;        /* dk_time_blocks of the last key */
    uint8_t idle;         /* no key for a moment: the page shows the hint */
} mapping_page;

/* A new opening on the first mapping of all groups: reads the list. */
void mapping_page_open(mapping_page *p, const mapping_page_effects *fx, dk_ui_view *view);
/* A key or a turn. */
mapping_page_answer mapping_page_key(mapping_page *p, const dk_input_event *e);
/* Takes in a list that changed outside, and the time. 1 when the page changed. */
int mapping_page_poll(mapping_page *p);

/* The row under the cursor. */
uint32_t mapping_page_cursor(mapping_page *p);
/* 1 when there is no mapping to show. */
int mapping_page_is_empty(const mapping_page *p);
/* Why the last thing was not done, or why the list was not read; MAPPING_REFUSAL_NONE for neither. */
mapping_refusal mapping_page_refusal(const mapping_page *p);
/* 1 when the page shows its hint. */
int mapping_page_hints(const mapping_page *p);

#endif
