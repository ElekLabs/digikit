/* dksp_page.h: the model behind the SHORTCUTS page, as the one place that links it defines it (the stories, and the system package: `package/shortcuts_link.rs` of core/runtime). The model is Rust (`dkrt-menu-list`, `ShortcutsPage` of
   `shortcuts/`): it owns the level (the list of modules, or the actions of one module), the cursor of each level and what the page is doing (browsing, capturing keys, waiting for the answer to the confirm
   of a stock combination, asking where to save), decides the marks and the bottom line, and draws nothing. Where its actions come from is its source (`BindingSource`), given when the page is made. These functions are
   package-internal; no module links them. Hand-written. */
#ifndef DKSP_PAGE_H
#define DKSP_PAGE_H
#include <stdint.h>

typedef struct dksp_page dksp_page; /* opaque: one page and its source */

/* One row of the level as the screen draws it (`CRow` of the Rust crate): upper case, NUL-ended text. */
typedef struct dksp_row {
    uint8_t kind;  /* DKSP_ROW_* (DKSP_ROW_CHOICE: a place to save to, with a name alone) */
    uint8_t marks; /* DKSP_MARK_* bits */
    char
        mark; /* the row's dk_column_mark (<dk/ui/components/column_row.h>), shown before the keys; 0 for none */
    char name[40]; /* a module's name, or an action's label */
    char keys[24]; /* an action's keys (FUNC+LEFT, TRK+TRIG1-16); a module's number of actions */
} dksp_row;

enum { DKSP_ROW_MODULE = 0, DKSP_ROW_ACTION = 1, DKSP_ROW_CHOICE = 2 };
enum { DKSP_MARK_CLASH = 1, DKSP_MARK_STOCK = 2, DKSP_MARK_CHANGED = 4, DKSP_MARK_PAGE_ONLY = 8 };

/* A line of text (`CLine`): the title, or the bottom line. */
typedef struct dksp_line {
    char text[64];
} dksp_line;

/* The rows of the level, the row the cursor is on and the first row of the window the list shows (the model scrolls by the stock rule over
   the rows the draw reports with dksp_page_shown). */
uint32_t dksp_page_count(const dksp_page *p);
uint32_t dksp_page_cursor(const dksp_page *p);
uint32_t dksp_page_top(const dksp_page *p);
/* The rows the box of the list holds: the draw reports them on every frame, before it reads the top. */
void dksp_page_shown(dksp_page *p, uint32_t rows);
/* Fills `out` with row `row` of the level; 0 past the last row. */
uint32_t dksp_page_row(const dksp_page *p, uint32_t row, dksp_row *out);
/* The title (SHORTCUTS, SHORTCUTS > MODULE, or SAVE <keys> FOR while the page asks where to save) and the bottom line (about the selected row, or what the page waits for; empty for nothing). */
void dksp_page_title(const dksp_page *p, dksp_line *out);
void dksp_page_note(const dksp_page *p, dksp_line *out);

/* One input event of the view (the fields of dk_input_event) at the block clock reading `now`. The answer (the values are the ones of `input_result` in core/menu-list shortcuts/capi.rs): */
enum {
    DKSP_INPUT_UNHANDLED = 0,
    DKSP_INPUT_CONSUMED = 1,
    DKSP_INPUT_MOVED = 2,
    DKSP_INPUT_CHANGED = 3, /* the page or a binding changed: draw again */
    DKSP_INPUT_CLOSE = 4    /* NO on the list of modules */
};
uint32_t dksp_page_input(dksp_page *p, uint32_t now, uint32_t kind, uint32_t control,
                         uint32_t flags, int32_t delta, uint32_t coarse);

/* Takes the chord the source captured, if it has one (the view calls it on each redraw); 1 when the page changed. */
uint32_t dksp_page_poll(dksp_page *p);

/* The view's stock confirm: two lines, copied before it returns. 0 when the question will be asked; its answer then goes to dksp_page_answer with the number dksp_page_opening gave at the question. */
typedef int32_t dksp_ask(const char *title, const char *text);

/* The number of the open page's opening, and the answer of a confirm asked in that opening: an answer for a page that is gone does nothing. 1 when the page changed. */
uint32_t dksp_page_opening(void);
enum {
    DKSP_ANSWER_NO = 0,
    DKSP_ANSWER_YES = 1,
    DKSP_ANSWER_UNASKED = 2 /* the confirm could not open: the page drops the keys and says so */
};
uint32_t dksp_page_answer(uint32_t opening, uint32_t how);

/* The page over the shortcuts service and its end (`package/shortcuts_link.rs` of core/runtime). The page is in the module arena; open answers NULL when the service is not up, is older than the page needs or the arena is full, and then sets `*why` to the status of the service (DK_E_CONTRACT: too old; DK_E_MISSING: not up) or to 0 for the arena. Closing NULL does nothing. */
dksp_page *dksp_page_open(int32_t *why, dksp_ask *ask);
void dksp_page_close(dksp_page *p);
/* Connects the page to its open view: the chords of its list go to the view pool, so no shortcut fires on a key the list acts on. NULL does nothing. */
void dksp_page_connect(dksp_page *p, void *view);

#endif
