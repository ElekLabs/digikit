/* The life of the stock popup and progress windows (window_life.h). */
#include "fw_block.h"
#include "fw_win_calls.h"
#include "window_life.h"
#include "window_pool.h"

static ui_windows g_windows;

uint32_t ui_window_reserve(uintptr_t owner, uint8_t kind)
{
    return ui_windows_reserve(&g_windows, owner, kind);
}

void ui_window_abandon(uint32_t handle)
{
    ui_windows_gone(&g_windows, handle);
}

uint32_t ui_window_show(uint32_t handle, uint8_t *blk)
{
    ui_windows_attach(&g_windows, handle, blk + 0x10);
    ui_win_detach_add(blk + 0x10, handle);
    if (ui_push_shared(blk))
        return handle;
    /* the push failed: our release destroyed the window, and no sweep will report it */
    ui_windows_gone(&g_windows, handle);
    return 0;
}

uint8_t *ui_window_get(uint32_t handle, uint8_t kind)
{
    return ui_windows_window(&g_windows, handle, kind);
}

void ui_window_close(uint32_t handle, uint8_t kind)
{
    uint8_t *win = ui_windows_request_close(&g_windows, handle, kind);
    if (win)
        ui_win_close(win);
}

void ui_window_gone(uint32_t handle)
{
    ui_windows_gone(&g_windows, handle);
}

void ui_window_drop_owner(uintptr_t owner)
{
    uint8_t *wins[DK_UI_WINDOWS];
    uint32_t n = ui_windows_close_owner(&g_windows, owner, wins, DK_UI_WINDOWS);
    for (uint32_t i = 0; i < n; i++)
        ui_win_close(wins[i]);
}
