/* browser_view.h: the MODULES browser view, the second way to show the module list (a debug switch opens it beside the stock list; it is not a setting, and the switch goes away in step 5 of docs/plans/digikit-menu.md, when this view replaces the stock list). It is the stock preset browser's layout on the design
   system's components (<dk/ui/components/browser_list.h>): the module under the cursor as one tall block (status word at the left, kind word at the right, the name scrolling when it is wider than
   its room), the other modules as compact rows (check, name, kind tag).

   The view owns what it shows: the model (`dkm_browser.h`: sort, visible rows, cursor), the scroll state, and one arena block for the rows, all freed when the view closes, whoever closed it. The
   menu owns the modules and their check marks; it hands the view a source of rows and learns of a YES (toggle) and of the close through it. Hand-written. */
#ifndef BROWSER_VIEW_H
#define BROWSER_VIEW_H
#include <stdint.h>
#include <dk/platform/ui.h>
#include "dkm_browser.h"

/* The menu's side of the view. `entry` fills row `i` (0 to count - 1): the model's entry (its texts stay valid while the view is open) and whether the module is checked. */
typedef struct browser_source {
    uint32_t count;
    void (*entry)(void *ctx, uint32_t i, dkm_entry *out, uint8_t *checked);
    void (*toggle)(
        void *ctx,
        uint32_t
            i); /* YES on module i, or LOAD or UNLOAD in the right panel; the view asks for the rows again after it */
    void (*info)(
        void *ctx, uint32_t i,
        dkm_info *
            out); /* INFO on module i: the facts for its page. The texts stay valid for this call only (the model copies them) */
    void (*closed)(void *ctx); /* once, when the view is gone */
    void *ctx;
} browser_source;

/* What browser_view_open answers. */
enum {
    BROWSER_OPENED = 1,   /* it opened, or it is open already (nothing changes) */
    BROWSER_REFUSED = 0,  /* no source, or one without `entry`, `toggle` or `info` */
    BROWSER_NO_ROOM = -1, /* no memory, no model or no view room */
    BROWSER_TOO_MANY =
        -2 /* more modules than DKRT_SCAN_MAX: the model holds no more, and a cut list is never shown */
};

/* Opens the view on the rows of `src` (copied): BROWSER_OPENED or the reason it did not open. The caller says why. */
int browser_view_open(dk_ui *ui, const browser_source *src);

/* The rows again from the source (after a change of the checks it did not make through the view). Nothing when the view is not open. */
void browser_view_refresh(void);

/* Closes the view; nothing when it is not open. `closed` of the source runs once. */
void browser_view_close(void);

/* 1 while the view is open. */
int browser_view_is_open(void);

#endif
