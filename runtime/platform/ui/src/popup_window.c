/* The stock Popup window (dk_ui_popup_open, dk_ui_popup_close): a PopupWindow of 0xa0 bytes built by the firmware's own text helper, so it has the stock timeout and keys. The helper copies
   the text (our string is destroyed right after it, as for the dialogs); the window closes itself at the end of its countdown and on NO, and the sweep frees it. The block's control-block vtable
   is the confirm window's, as for module views: its dispose calls slot 0 of the object, which is the Popup's own destructor (window_life.h). */
#include <dk/platform/ui.h>
#include "dk_fw_string.h"
#include "dk_fw_window.h"
#include "fw_block.h"
#include "label.h"
#include "owner_unload.h"
#include "window_life.h"
#include "window_pool.h"

dk_ui_popup *dk_ui_popup_open(dk_ui *ui, const char *text)
{
    char t[DK_UI_ROW];
    cut(t, sizeof t, text);
    uint32_t handle = ui_window_reserve(owner_of(ui), UI_WINDOW_POPUP);
    if (!handle)
        return 0;
    uint8_t *blk = ui_new_block(sizeof(PopupWindow), &fw_confirm_cb_vt);
    if (!blk) {
        ui_window_abandon(handle);
        return 0;
    }
    uint8_t alloc = 0;
    uint32_t s;
    dk_fw_string_std_string_ctor(&s, t, &alloc);
    dk_fw_window_popup_text_ctor(blk + 0x10, &s);
    dk_fw_string_std_string_dtor(&s);
    return (dk_ui_popup *)(uintptr_t)ui_window_show(handle, blk);
}

void dk_ui_popup_close(dk_ui_popup *popup)
{
    ui_window_close((uint32_t)(uintptr_t)popup, UI_WINDOW_POPUP);
}
