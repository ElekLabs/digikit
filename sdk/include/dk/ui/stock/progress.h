/* <dk/ui/stock/progress.h>: the stock tier, progress windows: `dk_ui_progress_open`, `dk_ui_progress_set` (the bar shows value / max) and `dk_ui_progress_close`. The firmware draws the window and the
   caller closes it; the handles, the clamping rules, the room (DK_UI_WINDOWS, shared with the other stock window) and the lifetime are documented where they are declared, in
   <dk/platform/ui.h>, which stays whole: the generated import header of the service `ui` (<dk/ui/gen/imports.h>) is one file per service and is not split by kind. This header
   re-exports them, so a module includes the tier by its name and no declaration is repeated. Since runtime 0.18.2. */
#ifndef DK_UI_STOCK_PROGRESS_H
#define DK_UI_STOCK_PROGRESS_H
#include <dk/platform/ui.h>
#endif
