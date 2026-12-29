/* mantra_page: the device page of the selected track. Only it uses input events and keys. */
#ifndef MANTRA_PAGE_H
#define MANTRA_PAGE_H
#include <dk/core/module.h>
#include <dk/platform/ui.h>

void mantra_page_init(dk_ui *ui);

/* The action (`shortcuts_action_fn`): opens the page, or closes it. */
void mantra_page_open(void *arg, uint32_t index);

#endif
