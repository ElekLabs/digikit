/* The module views of core/ui (dk_ui_view_open): the pool (view_pool.h) on the firmware's stock View. */
#ifndef DK_UI_MODULE_VIEWS_H
#define DK_UI_MODULE_VIEWS_H
#include <stdint.h>

/* One UI pass, at the clock reading `now` (`per_s` units a second): run the due `tick` of the open views and draw again. */
void ui_module_views_poll(uint32_t now, uint32_t per_s);
/* Views open now. */
uint32_t ui_module_views_used(void);
void ui_module_views_drop_owner(uintptr_t owner);

#endif
