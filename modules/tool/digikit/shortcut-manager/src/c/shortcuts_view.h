/* shortcuts_view: the page as a full-screen view of the module: DIGIKIT > Shortcut Manager opens it. It joins the page (shortcut_page.h) and its lists (page_lists.h) to the view and
 * to the calls of the shortcuts service and the binding list: keys go to the lists, the tick takes in what changed outside (the recorded keys, a module that came or went) and the
 * screen draws. One view at a time. */
#ifndef SHORTCUTS_VIEW_H
#define SHORTCUTS_VIEW_H
#include <dk/platform/ui.h>

/* The handle the views and the confirm use, and the device whose panel names the keys. */
void shortcuts_view_init(dk_ui *ui, uint32_t device);
/* The menu row: opens the page; nothing when it is open. */
void shortcuts_view_open(void *arg);

#endif
