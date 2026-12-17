/* mantra_page: the device page of digikit/mantra, opened by its shortcut. For each driven track it shows the
 * generator, its first value and the step mask in force. NO closes it. */
#ifndef MANTRA_PAGE_H
#define MANTRA_PAGE_H
#include <dk/core/module.h>
#include <dk/platform/ui.h>

/* The page opens through `ui`. */
void mantra_page_init(dk_ui *ui);

/* The shortcut action (`shortcuts_action_fn`): open the page, or close it when it is open. */
void mantra_page_open(void *arg, uint32_t index);

#endif
