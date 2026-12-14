/* The vtable calls of a firmware window (fw_win_calls.h). */
#include "fw_view.h"
#include "fw_win_calls.h"
#include "std_fn.h"
#include "window_life.h"

/* The sweep ran the window's detach callbacks, with the manager and the view as arguments: our word is the handle. */
static void inv_detach(const uint32_t *any)
{
    ui_window_gone(any[0]);
}

void ui_win_detach_add(uint8_t *win, uint32_t handle)
{
    fn f = ui_make_fn(handle, 0, inv_detach);
    ((void (*)(uint8_t *, fn *))vtable(win)[VT_DETACH_ADD])(win, &f);
}

void ui_win_close(uint8_t *win)
{
    ((void (*)(uint8_t *))vtable(win)[VT_CLOSE])(win);
}
