/**
 * @file dk/ui/stock/progress.h
 *
 * A stock progress window is a box with a title and a bar that the firmware draws.

   Use it for work that takes some time. Call `dk_ui_progress_open`, then `dk_ui_progress_set` with a value and a maximum, then `dk_ui_progress_close`.
   The window takes all keys and does not close by itself. The calls are described in <dk/platform/ui.h>, which this header includes. They need ui 0.18.2.

   Limits: the title has at most 23 characters. All modules share 4 popup and progress windows. */
#ifndef DK_UI_STOCK_PROGRESS_H
#define DK_UI_STOCK_PROGRESS_H
#include <dk/platform/ui.h>
#endif
