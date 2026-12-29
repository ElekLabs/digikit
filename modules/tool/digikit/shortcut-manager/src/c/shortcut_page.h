/* shortcut_page: the state of the page: the level (the modules with actions, or the actions of one module), the item under each cursor, and what the page is doing (browsing, recording
 * keys, asking about a stock combination, asking where to save). It decides what each key does and draws nothing. Where its data comes from and what it changes are the effects that the
 * caller passes in, so no firmware call is in this file. The row of each cursor belongs to the list of the view (page_lists.h); the page keeps which module and which action it is on,
 * so the cursor stays on them when the list changes. Every verb is safe to repeat. */
#ifndef SHORTCUT_PAGE_H
#define SHORTCUT_PAGE_H
#include <dk/platform/input_event.h>

#include "shortcut_list.h"

/* The calls of the shortcuts service and of the binding list, and the confirm; the first eight are the SDK's (<dk/platform/shortcuts.h>, <dk/platform/bindings.h>). */
typedef struct shortcut_effects {
    uint32_t (*revision)(void);
    int32_t (*list)(dk_shortcut_entry *out,
                    uint32_t max); /* sets `size` of the first entry itself */
    uint32_t (*stores)(void);
    int32_t (*capture)(uint32_t module, uint32_t action);
    int32_t (*capture_result)(dk_shortcut_capture *out); /* sets `size` itself */
    void (*capture_cancel)(void);
    int32_t (*rebind)(uint32_t module, uint32_t action, uint32_t scope, const uint8_t *source);
    int32_t (*reset)(uint32_t module, uint32_t action);
    /* Asks YES or NO; the answer comes back through shortcut_page_answer with `opening`. 0: it will be asked. */
    int32_t (*confirm)(const char *title, const char *text, uint32_t opening);
} shortcut_effects;

/* The lists of the page. */
enum { SHORTCUT_MODULES = 0, SHORTCUT_ACTIONS = 1, SHORTCUT_SCOPES = 2, SHORTCUT_LISTS = 3 };

/* What the page is doing. */
enum {
    SHORTCUT_BROWSING = 0,
    SHORTCUT_REFUSED, /* a recording could not start: the bottom line says so until the next key */
    SHORTCUT_NOT_SAVED, /* a change was not saved: the bottom line says why until the next key */
    SHORTCUT_SAVE_PROJECT, /* a change wrote the project: the bottom line says to save it until the next key */
    SHORTCUT_CAPTURING,  /* the service takes the next keys */
    SHORTCUT_CONFIRMING, /* the confirm of a stock combination is open */
    SHORTCUT_CHOOSING    /* the list asks where to save */
};

/* What shortcut_page_key and the lists answer. */
enum {
    SHORTCUT_PASS = 0, /* the key is not the page's */
    SHORTCUT_TAKEN,    /* the page used it */
    SHORTCUT_ROUTE,    /* the list of the page decides */
    SHORTCUT_CLOSE     /* NO on the modules */
};

#define SHORTCUT_LINE_BYTES 64

typedef struct shortcut_page {
    const shortcut_effects *fx;
    uint32_t opening; /* counts the openings: a late answer of a confirm names an old one */
    uint32_t revision;
    uint8_t unread; /* the list was not read yet, or the read failed */
    uint8_t level;  /* SHORTCUT_MODULES or SHORTCUT_ACTIONS */
    uint8_t mode;
    int32_t why;     /* the status of the change that was not saved */
    uint32_t module; /* the module under the cursor of the modules; on the actions, the open one */
    uint32_t action; /* the action under the cursor of the actions */
    uint32_t record_module, record_action; /* the action being recorded */
    dk_shortcut_capture chord;             /* the keys that were recorded */
    shortcut_list list;
} shortcut_page;

/* A new opening on the first module: reads the list. `device` is whose panel names the keys (dk_module_ctx_device). */
void shortcut_page_open(shortcut_page *p, const shortcut_effects *fx, uint32_t device);
/* The page closes: a recording ends. */
void shortcut_page_close(shortcut_page *p);
/* Takes in a changed list and the recorded keys. 1 when the page changed. */
int shortcut_page_poll(shortcut_page *p);
/* The answer to the confirm asked in `opening`. 1 when the page changed. */
int shortcut_page_answer(shortcut_page *p, uint32_t opening, int yes);

/* The list that shows. */
uint32_t shortcut_page_view(const shortcut_page *p);
/* The rows of the list `view`. */
uint32_t shortcut_page_count(const shortcut_page *p, uint32_t view);
/* The row of the module or action that the cursor of `view` is on, or -1 when the list does not hold it. */
int32_t shortcut_page_row_of_cursor(const shortcut_page *p, uint32_t view);
/* The cursor of `view` is on `row` now. */
void shortcut_page_moved(shortcut_page *p, uint32_t view, uint32_t row);

/* A key or a turn, before the list sees it; `row` is the cursor of the list that shows. PASS, TAKEN or ROUTE. */
int shortcut_page_key(shortcut_page *p, const dk_input_event *e, uint32_t row);
/* What the list reported: YES on `row`, NO, or LEFT and RIGHT (`by` below or above 0). */
void shortcut_page_picked(shortcut_page *p, uint32_t row);
int shortcut_page_back(shortcut_page *p); /* TAKEN, or CLOSE */
void shortcut_page_adjusted(shortcut_page *p, uint32_t row, int32_t by, int func);

/* What the screen reads: row `row` of the list that shows, the title and the bottom line (SHORTCUT_LINE_BYTES). */
void shortcut_page_row(const shortcut_page *p, uint32_t row, shortcuts_screen_row *out);
void shortcut_page_title(const shortcut_page *p, char *out);
void shortcut_page_note(const shortcut_page *p, char *out);

#endif
