/* Which refusals core/ui has told already: a small table of (owner, kind) pairs, with no firmware and no runtime call, so the host can test it
   (runtime/platform/ui/host/tests/refusals.rs). open_refused.c owns the one table and logs the first refusal of each pair. A module that is refused again and again (a timer set on every pass, a
   confirm asked on every key) makes one log line, not a flood; an owner that unloads forgets its pairs, so its next load tells again. The table holds UI_REFUSAL_OWNERS owners; when it is full the
   oldest entry is replaced (a pair may then be told a second time: the log stays bounded). */
#ifndef DK_UI_REFUSALS_H
#define DK_UI_REFUSALS_H
#include <stdint.h>

/* The `what` of DK_LOG_UI_OPEN_REFUSED: the call that was refused. */
enum {
    UI_OPEN_VIEW = 1,    /* dk_ui_view_open returned no view */
    UI_OPEN_CONFIRM = 2, /* dk_ui_confirm: a dialog was open (or no memory) */
    UI_OPEN_CHOICE = 3,  /* dk_ui_choice, dk_ui_choice_at */
    UI_OPEN_TEXT = 4,    /* dk_ui_text_input */
    UI_OPEN_TICK = 5,    /* dk_ui_tick: no timer free, or the poll could not start */
    UI_OPEN_CHORDS = 6,  /* dk_ui_view_set_chords: a wrong list, or a view that is not open */
    UI_OPEN_TEXT_PAGE =
        7 /* dk_ui_menu_new of a DK_UI_TEXT_PAGE: the package's scroll service refused the page (no hook, or a slot it cannot use) */
};

#define UI_REFUSAL_OWNERS 8

typedef struct ui_refusals {
    uintptr_t owner[UI_REFUSAL_OWNERS]; /* 0: free */
    uint8_t kinds[UI_REFUSAL_OWNERS];   /* bit `kind` of the kinds told for the owner */
    uint8_t next;                       /* the entry replaced when the table is full */
} ui_refusals;

/* 1 when this is the first refusal of `kind` (1 to 7) for `owner` since the owner loaded, 0 when it was told already. An owner of 0 or a kind outside 1 to 6: 0. */
int ui_refusals_first(ui_refusals *t, uintptr_t owner, uint32_t kind);

/* `owner` unloads: its pairs are forgotten. */
void ui_refusals_drop_owner(ui_refusals *t, uintptr_t owner);

#endif
