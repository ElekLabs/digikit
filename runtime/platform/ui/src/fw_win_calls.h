/* The two calls into a pushed firmware window that go through its vtable (a 32-bit word on the device, so the host test of window_life.c supplies its own): register the
   detach callback (View slot 16) and flag the window for removal (slot 10, close). Both are the View's own, as the dialogs and module views use them. */
#ifndef DK_UI_FW_WIN_CALLS_H
#define DK_UI_FW_WIN_CALLS_H
#include <stdint.h>

/* The window leaves the stack: the sweep runs slot 7, which runs the callback that ends in ui_window_gone(handle). */
void ui_win_detach_add(uint8_t *win, uint32_t handle);
/* Flag the window for removal (only flags: the sweep removes it later). */
void ui_win_close(uint8_t *win);

#endif
