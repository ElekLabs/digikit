/**
 * @file dk/ui/stock/popup.h
 *
 * A stock popup is a short box of text that the firmware draws over the screen and closes after its timeout.

   Use it to tell the user something for a moment. Call `dk_ui_popup_open` with your screen handle and the text, and `dk_ui_popup_close` to close it early.
   The calls are described in <dk/platform/ui.h>, which this header includes. They need ui 0.18.2.

   Limits: the text has at most 23 characters. All modules share 4 popup and progress windows. */
#ifndef DK_UI_STOCK_POPUP_H
#define DK_UI_STOCK_POPUP_H
#include <dk/platform/ui.h>
#endif
