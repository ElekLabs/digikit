/* The stock Progress window (dk_ui_progress_open, dk_ui_progress_set, dk_ui_progress_close): a ProgressWindow of 0x88 bytes built by the firmware's constructor, which copies the title.
   It is modal and never closes by itself, so its owner closes it; an owner that unloads has it closed (window_life.h). The block is the confirm window's, as for module views. */
#include <dk/platform/ui.h>
#include "dk_fw_window.h"
#include "fw_block.h"
#include "label.h"
#include "owner_unload.h"
#include "progress_range.h"
#include "window_life.h"
#include "window_pool.h"

dk_ui_progress *dk_ui_progress_open(dk_ui *ui, const char *title)
{
    char t[DK_UI_ROW];
    cut(t, sizeof t, title);
    uint32_t handle = ui_window_reserve(owner_of(ui), UI_WINDOW_PROGRESS);
    if (!handle)
        return 0;
    uint8_t *blk = ui_new_block(sizeof(ProgressWindow), &fw_confirm_cb_vt);
    if (!blk) {
        ui_window_abandon(handle);
        return 0;
    }
    dk_fw_window_progress_ctor(blk + 0x10, t);
    return (dk_ui_progress *)(uintptr_t)ui_window_show(handle, blk);
}

void dk_ui_progress_set(dk_ui_progress *progress, int32_t value, int32_t max)
{
    uint8_t *win = ui_window_get((uint32_t)(uintptr_t)progress, UI_WINDOW_PROGRESS);
    if (!win)
        return;
    ui_progress_range(value, max, &value, &max);
    dk_fw_window_progress_set(win, value, max);
}

void dk_ui_progress_close(dk_ui_progress *progress)
{
    ui_window_close((uint32_t)(uintptr_t)progress, UI_WINDOW_PROGRESS);
}
