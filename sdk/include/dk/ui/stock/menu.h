/* <dk/ui/stock/menu.h>: the stock tier, menus: the firmware draws these (core/ui builds them with the firmware's own views), so a module describes a menu and does not draw it.
   `dk_ui_menu_desc`, the flags (DK_UI_TEXT_PAGE, DK_UI_LIST, DK_UI_WIDE), `dk_ui_menu_new` and the row calls (`dk_ui_menu_add_text`, `add_action`, `add_submenu`, `add_toggle`,
   `add_value`, `dk_ui_menu_check`, `open`, `close`, `select`, `refresh`) are declared in <dk/platform/ui.h>, which stays whole: the prototypes come from the generated import
   header of the service `ui` (<dk/ui/gen/imports.h>), one header per service, and are not split by kind. This header re-exports them, so a module includes the tier by its name and
   no declaration is repeated. */
#ifndef DK_UI_STOCK_MENU_H
#define DK_UI_STOCK_MENU_H
#include <dk/platform/ui.h>
#endif
