/* dksp_page.h: the model behind the SHORTCUTS page, as the one place that links it defines it (the stories now, the system package later). The model is Rust (`dkrt-menu-list`, `ShortcutsPage` of
   `shortcuts/`): it owns the cursor and what the page is doing (browsing, capturing keys, waiting for the answer to the confirm of a stock combination), groups the actions by module and decides the marks, and draws nothing.
   Where its actions come from is its source (`BindingSource`), given when the page is made. These functions are package-internal; no module links them. Hand-written. */
#ifndef DKSP_PAGE_H
#define DKSP_PAGE_H
#include <stdint.h>

typedef struct dksp_page dksp_page; /* opaque: one page and its source */

/* One row as the screen draws it (`CRow` of the Rust crate): upper case, NUL-ended text. */
typedef struct dksp_row {
    uint8_t kind;        /* DKSP_ROW_* */
    uint8_t marks;       /* DKSP_MARK_* bits */
    char name[40];       /* a header's module, or an action's label */
    char keys[24];       /* an action's keys: FUNC+LEFT, TRK+TRIG1-16 */
    char tag[8];         /* the first mark's word: what a short row shows; empty for none */
    char marks_text[40]; /* every mark's word */
    char winner[24];     /* the module that holds the keys when the row clashes; empty otherwise */
} dksp_row;

enum { DKSP_ROW_HEADER = 0, DKSP_ROW_ACTION = 1 };
enum { DKSP_MARK_CLASH = 1, DKSP_MARK_STOCK = 2, DKSP_MARK_CHANGED = 4, DKSP_MARK_PAGE_ONLY = 8 };

/* What the page asks besides the list (`CPrompt`). */
typedef struct dksp_prompt {
    uint8_t kind;  /* DKSP_PROMPT_* */
    char text[40]; /* capturing: the action's label */
} dksp_prompt;

enum { DKSP_PROMPT_NONE = 0, DKSP_PROMPT_CAPTURING = 1 };

/* The rows shown (a header for each module, then its actions) and the row the cursor is on. */
uint32_t dksp_page_count(const dksp_page *p);
uint32_t dksp_page_cursor(const dksp_page *p);
/* Fills `out` with row `row`; 0 past the last row. */
uint32_t dksp_page_row(const dksp_page *p, uint32_t row, dksp_row *out);
void dksp_page_prompt(const dksp_page *p, dksp_prompt *out);

/* One input event of the view (the fields of dk_input_event) at the block clock reading `now`. The answer (the values are the ones of `input_result` in core/menu-list shortcuts/capi.rs): */
enum {
    DKSP_INPUT_UNHANDLED = 0,
    DKSP_INPUT_CONSUMED = 1,
    DKSP_INPUT_MOVED = 2,
    DKSP_INPUT_CHANGED = 3, /* the page or a binding changed: draw again */
    DKSP_INPUT_CLOSE = 4    /* NO on the list */
};
uint32_t dksp_page_input(dksp_page *p, uint32_t now, uint32_t kind, uint32_t control,
                         uint32_t flags, int32_t delta, uint32_t coarse);

/* The answer to the stock confirm the source was asked for (1 YES keeps the keys, 0 NO or a busy confirm drops them); 1 when the page changed. */
uint32_t dksp_page_answer(dksp_page *p, uint32_t yes);

/* Takes the chord the source captured, if it has one (the view calls it on each redraw); 1 when the page changed. */
uint32_t dksp_page_poll(dksp_page *p);

#endif
