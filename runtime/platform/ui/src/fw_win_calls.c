/* The vtable calls of a firmware window (fw_win_calls.h). */
#include "fw_view.h"
#include "fw_win_calls.h"
#include "view_detach.h"
#include "window_life.h"

void ui_win_detach_add(uint8_t *win, uint32_t handle)
{
    ui_view_on_detach(win, handle, ui_window_gone);
}

void ui_win_close(uint8_t *win)
{
    ((void (*)(uint8_t *))vtable(win)[VT_CLOSE])(win);
}
