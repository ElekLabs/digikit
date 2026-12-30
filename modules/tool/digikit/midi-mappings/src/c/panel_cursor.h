/* panel_cursor: the cursor of a side panel: a dk_focus with one list of `count` plain rows, and what a key does in the panel. The menu and the filter of the page use it. */
#ifndef MIDI_PANEL_CURSOR_H
#define MIDI_PANEL_CURSOR_H
#include <dk/ui/components/browser_list.h>
#include <dk/ui/controls/focus.h>

typedef enum panel_answer {
    PANEL_TAKEN,  /* the key is used, the panel stays */
    PANEL_PICKED, /* YES: the row under the cursor */
    PANEL_LEFT,
    PANEL_RIGHT,
    PANEL_BACK /* NO */
} panel_answer;

typedef struct panel_cursor {
    dk_focus focus;
    dk_component list;
    uint32_t count;
} panel_cursor;

/* A panel of `count` rows of `view` with the cursor on `at`. */
void panel_cursor_open(panel_cursor *p, dk_ui_view *view, uint32_t count, uint32_t at);
/* The panel has `count` rows now; the cursor goes to `at`. */
void panel_cursor_rows(panel_cursor *p, uint32_t count, uint32_t at);
/* A key or a turn. A panel takes every one. */
panel_answer panel_cursor_key(panel_cursor *p, const dk_input_event *e);
/* The row under the cursor. */
uint32_t panel_cursor_at(panel_cursor *p);
/* The rows that the panel's box holds, after a draw. */
void panel_cursor_shown(panel_cursor *p, uint32_t rows);
/* The first row to draw. */
uint32_t panel_cursor_top(panel_cursor *p);

#endif
