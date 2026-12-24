/* pages_view.h: the views of the DIGIKIT root, ABOUT, HEALTH and MEMORY. Each view owns its state (the cursor or the scroll position: dkm_pages.h) and a copy of what it shows, in an arena block
   freed when the view closes, whoever closed it. The menu owns the figures and fills them in. Hand-written. */
#ifndef PAGES_VIEW_H
#define PAGES_VIEW_H
#include <stdint.h>
#include <dk/platform/ui.h>
#include "dkm_pages.h"

/* The most rows of a gauge page: every pool of the ledger, and the second row of an internal one. */
enum { PAGES_GAUGES = DKRT_POOL_MAX + 4 };

/* The root. `safe` fills nothing: it answers why safe mode is on, or NULL. `picked` gets a DKM_ROOT_*. Opening it while it is open changes nothing. 0: no room. */
typedef struct pages_root {
    const char *(*safe)(void);
    void (*picked)(uint32_t action);
} pages_root;
int pages_root_open(dk_ui *ui, const pages_root *menu);

/* ABOUT: `fill` writes the page's rows, once, at the open. 0: no room. */
int pages_about_open(dk_ui *ui, void (*fill)(dkm_about_page *out));

/* HEALTH and MEMORY: `fill` writes up to `cap` rows and returns their count; it runs at the open and at each pages_gauge_refresh. The scroll position stays. 0: no room. */
int pages_gauge_open(dk_ui *ui, const char *title, uint32_t (*fill)(dkm_gauge *out, uint32_t cap));
void pages_gauge_refresh(void);
/* 1 while a gauge page is open. */
int pages_gauge_is_open(void);

#endif
