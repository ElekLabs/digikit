/* The handles of the stock popup and progress windows (dk_ui_popup_open, dk_ui_progress_open): a small table with no firmware and no runtime call, so the host can test it
   (runtime/platform/ui/host/tests/window_life.rs runs it through window_life.c, which owns the one table).

   A handle is a serial number, never 0 and never reused, so a handle that is closed already (or one whose window the firmware removed) finds no slot and does nothing. A slot
   is RESERVED while its window is built, OPEN once the firmware window is pushed, CLOSING after a close was asked (the firmware has not swept the window yet: it only flags
   it) and FREE again when the firmware reports the window gone (`ui_windows_gone`, the detach callback of the sweep). A slot is not reused before that: the window is alive
   until the sweep. The table keeps no pointer into a module: an owner that unloads has its windows closed and nothing else. */
#ifndef DK_UI_WINDOW_POOL_H
#define DK_UI_WINDOW_POOL_H
#include <stdint.h>
#include <dk/platform/ui.h>

enum { UI_WINDOW_POPUP = 1, UI_WINDOW_PROGRESS };

typedef struct ui_window_slot {
    uint8_t state;
    uint8_t kind; /* UI_WINDOW_* */
    uint32_t handle;
    uintptr_t owner;
    uint8_t *win; /* the firmware window object, 0 while RESERVED */
} ui_window_slot;

typedef struct ui_windows {
    ui_window_slot slot[DK_UI_WINDOWS];
    uint32_t serial;
} ui_windows;

/* Take a slot for a window of `kind` that `owner` asked for. The handle, or 0 when no slot is free. */
uint32_t ui_windows_reserve(ui_windows *p, uintptr_t owner, uint8_t kind);

/* The window is built: the slot is OPEN and holds it. */
void ui_windows_attach(ui_windows *p, uint32_t handle, uint8_t *win);

/* The window of an open handle of `kind`, 0 for any other handle (closed, gone, another kind). */
uint8_t *ui_windows_window(const ui_windows *p, uint32_t handle, uint8_t kind);

/* A close is asked: the slot is CLOSING and the window is returned once; 0 when the handle is not open (the caller then does nothing). */
uint8_t *ui_windows_request_close(ui_windows *p, uint32_t handle, uint8_t kind);

/* The slot is FREE: the window left the view stack (the sweep ran its detach callback), or its push failed. No effect on a handle that is not in the table. */
void ui_windows_gone(ui_windows *p, uint32_t handle);

/* `owner` unloads: each of its open windows is CLOSING and goes into `wins` (up to `max`); returns how many. */
uint32_t ui_windows_close_owner(ui_windows *p, uintptr_t owner, uint8_t **wins, uint32_t max);

#endif
