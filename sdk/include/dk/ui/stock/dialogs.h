/* <dk/ui/stock/dialogs.h>: the stock tier, dialogs and popups the firmware draws: `dk_ui_confirm` (YES/NO), `dk_ui_choice` and `dk_ui_choice_at` (a choice of items),
   `dk_ui_message` (two centred lines) and `dk_ui_toast` (a short message that goes away), and the naming screen `dk_ui_text_input`. Declared in <dk/platform/ui.h>, which stays
   whole: the generated import header of the service `ui` (<dk/ui/gen/imports.h>) is one file per service and is not split by kind. This header re-exports them, so a module includes
   the tier by its name and no declaration is repeated. */
#ifndef DK_UI_STOCK_DIALOGS_H
#define DK_UI_STOCK_DIALOGS_H
#include <dk/platform/ui.h>
#endif
