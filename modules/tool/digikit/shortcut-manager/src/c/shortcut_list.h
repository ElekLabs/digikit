/* shortcut_list: the actions as the shortcuts service lists them, grouped by module (the service keeps the actions of one module together, in load order), and the text of a row of
 * the page. Module `k` is the k-th run of one `module`. No firmware call. */
#ifndef SHORTCUT_LIST_H
#define SHORTCUT_LIST_H
#include <dk/platform/shortcuts.h>

#include "shortcuts_screen.h"

typedef struct shortcut_list {
    uint32_t device; /* whose panel names the keys (dk_module_ctx_device) */
    uint32_t count;
    dk_shortcut_entry entry[DK_MAX_SHORTCUT_ACTIONS];
} shortcut_list;

/* The modules of the list. */
uint32_t shortcut_list_modules(const shortcut_list *l);
/* The actions of module `k`: how many, the first of them in `first`. 0 past the last module. */
uint32_t shortcut_list_span(const shortcut_list *l, uint32_t k, uint32_t *first);
/* The number of the module `module` (`dk_shortcut_entry.module`), or -1. */
int32_t shortcut_list_module(const shortcut_list *l, uint32_t module);
/* The index of the action, or -1. */
int32_t shortcut_list_find(const shortcut_list *l, uint32_t module, uint32_t action);

/* The row of module `k`: its id, its number of actions, and `!` when some of its actions clash. */
void shortcut_list_module_row(const shortcut_list *l, uint32_t k, shortcuts_screen_row *out);
/* The row of action `index`: its label, its keys and the first of its marks. */
void shortcut_list_action_row(const shortcut_list *l, uint32_t index, shortcuts_screen_row *out);

#endif
