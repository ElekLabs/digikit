/* The life of the stock popup and progress windows (popup_window.c, progress_window.c): the one table of handles (window_pool.h) and the firmware half of it. A window is a make_shared
   block built by hand (0x10 control block, then the object), pushed on the Brain's view manager; our own count is released after the push, so the firmware frees the window in its sweep
   (finding 188, section 5). Closing only flags it (slot 10): the sweep runs its detach callback (`ui_window_gone` frees the handle), then its destructor. */
#ifndef DK_UI_WINDOW_LIFE_H
#define DK_UI_WINDOW_LIFE_H
#include <stdint.h>

/* A handle for a window of `kind` (window_pool.h) of `owner`; 0 when the table is full. */
uint32_t ui_window_reserve(uintptr_t owner, uint8_t kind);
/* The window could not be built: the handle goes. */
void ui_window_abandon(uint32_t handle);
/* The window object of the block `blk` is built: hold it under `handle`, register the detach callback and push it. The handle, or 0 when the push failed (the handle is free). */
uint32_t ui_window_show(uint32_t handle, uint8_t *blk);

/* The window of an open handle of `kind`, 0 when the handle is closed or gone. */
uint8_t *ui_window_get(uint32_t handle, uint8_t kind);
/* Ask for the close of an open handle of `kind`; no effect on any other. */
void ui_window_close(uint32_t handle, uint8_t kind);
/* The firmware removed the window (the detach callback of the sweep). */
void ui_window_gone(uint32_t handle);
/* The owner unloads: close each of its windows. */
void ui_window_drop_owner(uintptr_t owner);

#endif
