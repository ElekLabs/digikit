/* page_lists: the cursors of the page's lists: one dk_focus for each list (the modules, the actions, where to save), which owns its row, its window and its knob. It gives the list
 * that shows the events of the view and tells the page what the list reports. The view and the stories use it. */
#ifndef SHORTCUT_PAGE_LISTS_H
#define SHORTCUT_PAGE_LISTS_H
#include <dk/ui/components/browser_list.h>
#include <dk/ui/controls/focus.h>
#include <dk/ui/ui.h>

#include "shortcut_page.h"

typedef struct page_lists {
    dk_ui_view *view;
    uint32_t shows; /* the list that showed last (SHORTCUT_MODULES, ...) */
    dk_component list[SHORTCUT_LISTS];
    dk_focus focus[SHORTCUT_LISTS];
} page_lists;

/* The lists of the open view, on the page as it opened. */
void page_lists_open(page_lists *l, dk_ui_view *view, const shortcut_page *p);
/* A key or a turn: SHORTCUT_PASS, SHORTCUT_TAKEN or SHORTCUT_CLOSE. */
int page_lists_key(page_lists *l, shortcut_page *p, const dk_input_event *e);
/* The recorded keys, the answer of the confirm and a changed list are in the page: the lists follow it. Call it after shortcut_page_poll or shortcut_page_answer changed the page. */
void page_lists_follow(page_lists *l, shortcut_page *p);

/* The row the cursor of the list that shows is on. */
uint32_t page_lists_row(page_lists *l, const shortcut_page *p);
/* The rows of the list `view` for the focus: a count, none of them a header. */
dk_browser_view page_lists_rows(const shortcut_page *p, uint32_t view);

#endif
