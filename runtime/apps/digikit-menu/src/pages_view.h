/* pages_view.h: the views of the DIGIKIT root and of its read-only pages (ABOUT, HEALTH and MEMORY). Each view owns its state (the cursor or the scroll position: dkm_pages.h) and, for a page,
   the facts its rows are read from, in an arena block freed when the view closes, whoever closed it. The menu owns the figures. Hand-written. */
#ifndef PAGES_VIEW_H
#define PAGES_VIEW_H
#include <stdint.h>
#include <dk/platform/ui.h>
#include "dkm_pages.h"

/* The root. `safe` answers why safe mode is on, or NULL. `picked` gets the DKM_ROOT_* of a fixed row; a module's row is the view's to open. Opening it while it is open changes nothing. 0: no room. */
typedef struct pages_root {
    const char *(*safe)(void);
    void (*picked)(uint32_t action);
} pages_root;
int pages_root_open(dk_ui *ui, const pages_root *menu);

/* One read-only page. */
typedef struct pages_page {
    const char *title;
    uint32_t logo;   /* 1: the logo stands left of the rows */
    uint32_t gauges; /* 1: label, bar, value */
    /* Returns the rows of the page; writes row `i` into `out` when there is one. */
    uint32_t (*row)(void *facts, uint32_t i, dkm_row *out);
} pages_page;

/* Opens a page: returns `bytes` for the facts its rows are read from, which the caller fills before the next UI pass, or NULL for no room (or a page open already). */
void *pages_page_open(dk_ui *ui, const pages_page *page, uint32_t bytes);
/* 1 while a page is open. */
int pages_page_is_open(void);

#endif
