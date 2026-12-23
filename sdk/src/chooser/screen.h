/* The chooser screen (sdk/src/chooser/screen.c): what the sample chooser shows, on the components of the UI system (docs/design/design-system.md). It owns one view, one focus for each level (the slot
   list and the file browser), the side panel, and the INFO page; no other code holds a cursor, a window, a scroll position or a panel state. The flow (sdk/src/chooser/chooser.c) owns the rows and what a key
   means; it gives the screen a row source and an event table, and the screen never reads the pool or the files.

   The screen pulls: each frame it asks `count` and then `cells` for the rows of its window only, so nothing is pushed and nothing is refreshed. The flow owns every row index, the ".." row, the status rows and
   "+N MORE" included: the screen makes none.

   Two levels, each with its own cursor (going back to the slot list restores the slot you came from):
     slot list       the rows as a list with a tall cursor block (dk_focus_list_draw), the title bar over them;
     file browser    the stock sample browser's look and keys (finding 234): a folder bar, plain rows at pitch 8, the window follows the cursor, FUNC pages by 7, the level knob does nothing,
                     FUNC with LEFT or RIGHT walks the folders (the `walk` event), NO goes back.
   RIGHT on a row asks the flow for a side panel (`panel_open`); YES on a panel row reports it (`action`) and closes the panel. The INFO page is a snapshot taken when `set_info` runs.

   Everything runs in the UI task. One screen exists at a time (statics); `dk_chooser_screen_open` is safe to repeat. Shared SDK source, linked into the module that calls it. */
#ifndef DK_CHOOSER_SCREEN_H
#define DK_CHOOSER_SCREEN_H
#include <stdint.h>
#include <dk/chooser/logic.h>
#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/platform/ui.h>

enum { DK_CHOOSER_LEVEL_SLOTS = 0, DK_CHOOSER_LEVEL_BROWSER = 1, DK_CHOOSER_LEVELS = 2 };

enum {
    DK_CHOOSER_PANEL_ROWS = 4,  /* the rows of the side panel, the most */
    DK_CHOOSER_PANEL_TEXT = 16, /* a panel row, NUL included */
    DK_CHOOSER_INFO_TEXT =
        384 /* the text of the INFO page, NUL included: the lines as `set_info` copies them */
};

/* The rows of one level. The flow fills it and keeps it (static); the screen only calls it. */
typedef struct dk_chooser_rows {
    uint32_t size;                /* sizeof (dk_chooser_rows) */
    uint32_t (*count)(void *arg); /* the rows now; 0 while they are not known */
    void (*cells)(
        void *arg, uint32_t first, uint32_t n,
        dk_chooser_cell *
            out); /* rows first .. first + n - 1 into out[0 .. n - 1]; the flow may use one scratch for its paths */
    const char *empty; /* NULL, or the text shown centred when count is 0 */
    void *arg;
} dk_chooser_rows;

/* What the keys mean, the flow's decisions. Every call is optional (NULL is "nothing"). The screen's state is settled before each call. */
typedef struct dk_chooser_events {
    uint32_t size;                           /* sizeof (dk_chooser_events) */
    void (*picked)(void *arg, uint32_t row); /* YES on `row` */
    void (*back)(void *arg);                 /* NO on the list */
    void (*panel_open)(
        void *arg,
        uint32_t
            row); /* RIGHT on `row`: the flow calls `dk_chooser_screen_set_panel` (nothing opens when it does not) */
    void (*action)(
        void *arg, uint32_t row,
        uint32_t
            item); /* YES on item `item` of the panel opened for `row`; the panel is closed already */
    void (*walk)(void *arg,
                 int32_t direction); /* FUNC with LEFT (-1) or RIGHT (1) in the browser */
    void (*closed)(void *arg);       /* the system closed the view (not a call of `close`) */
    void *arg;
} dk_chooser_events;

/* Opens the view (a second call gives the view that is open) with the title of the slot list, level SLOTS. DK_OK, or a negative DK_E_* code (no view: DK_E_NOMEM). */
int32_t dk_chooser_screen_open(dk_ui *ui, const char *title);
/* Closes the view. Repeatable; does nothing when none is open. Calls no event. */
void dk_chooser_screen_close(void);
/* 1 while the view is open. */
int32_t dk_chooser_screen_is_open(void);
/* Gives `level` its row source and events (kept by pointer: static memory). The cursor of the level is kept. */
void dk_chooser_screen_set_level(int32_t level, const dk_chooser_rows *rows,
                                 const dk_chooser_events *events);
/* Shows `level`: its focus, its cursor and its panel state. Its chords go to the view pool. */
void dk_chooser_screen_show(int32_t level);
/* The folder bar of the browser level (copied; cut to what fits). */
void dk_chooser_screen_set_folder(const char *text);
/* Puts the cursor of `level` on `row`. Applied on the next draw, when `count` is the count of that moment, and kept in range: a row that does not exist (yet) gives the last. */
void dk_chooser_screen_select(int32_t level, uint32_t row);
/* The row of the cursor of `level` (0 when there is none). */
uint32_t dk_chooser_screen_selected(int32_t level);
/* The rows of the side panel for the row of the cursor: `n` texts (at most DK_CHOOSER_PANEL_ROWS, each cut to DK_CHOOSER_PANEL_TEXT - 1), copied; the panel opens with the cursor on the first. n 0 opens nothing. */
void dk_chooser_screen_set_panel(const char *const *texts, uint32_t n);
/* Opens the INFO page with `n` lines of text (copied, at most DK_CHOOSER_INFO_TEXT - 1 characters in all; the page wraps them by width at its first draw). NO closes the page. */
void dk_chooser_screen_set_info(const char *const *lines, uint32_t n);
#endif
