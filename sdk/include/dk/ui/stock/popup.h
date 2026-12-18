/* <dk/ui/stock/popup.h>: the stock tier, popups: `dk_ui_popup_open` (a short box that closes by itself after the firmware's timeout) and `dk_ui_popup_close`. The firmware draws the window and the
   caller closes it; the handles, the clamping rules, the room (DK_UI_WINDOWS, shared with the other stock window) and the lifetime are documented where they are declared, in
   <dk/platform/ui.h>, which stays whole: the generated import header of the service `ui` (<dk/ui/gen/imports.h>) is one file per service and is not split by kind. This header
   re-exports them, so a module includes the tier by its name and no declaration is repeated. Since runtime 0.18.2. */
#ifndef DK_UI_STOCK_POPUP_H
#define DK_UI_STOCK_POPUP_H
#include <dk/platform/ui.h>
#endif
