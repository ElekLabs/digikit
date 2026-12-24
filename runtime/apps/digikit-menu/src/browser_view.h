/* browser_view.h: the MODULES browser view, the module list of the DIGIKIT menu. It is the stock preset browser's layout on the design system's components (<dk/ui/components/browser_list.h>): the
   module under the cursor as one tall block (status word at the left, kind word at the right, the name scrolling when it is wider than its room), the other modules as compact rows (check, name,
   kind tag).

   The view owns what it shows: the model (`dkm_browser.h`: sort, visible rows, cursor), the scroll state, and arena blocks for the rows, all freed when the view closes, whoever closed it. The
   menu owns the modules, their selection and an apply; it hands the view a source of rows and learns of a YES (toggle), of NO and of the close through it. Hand-written. */
#ifndef BROWSER_VIEW_H
#define BROWSER_VIEW_H
#include <stdint.h>
#include <dk/platform/ui.h>
#include "dkm_browser.h"

/* The menu's side of the view. `count` and `entry` are read again on every refresh: a scan changes them. */
typedef struct browser_source {
    uint32_t (*count)(void *ctx);
    /* Fills row `i` (0 to count - 1): the model's entry (its texts stay valid until the next refresh) and whether the module is checked. */
    void (*entry)(void *ctx, uint32_t i, dkm_entry *out, uint8_t *checked);
    void (*toggle)(
        void *ctx,
        uint32_t
            i); /* YES on module i, or LOAD or UNLOAD in the right panel; the view asks for the rows again after it */
    void (*info)(
        void *ctx, uint32_t i,
        dkm_info *
            out); /* INFO on module i: the facts for its page. The texts stay valid for this call only (the model copies them) */
    void (*settings)(void *ctx, uint32_t i); /* SETTINGS... on module i */
    /* NO at the list: 1 when the menu keeps the view (it asks first), 0 to close it. */
    int (*back)(void *ctx);
    /* 1 while an apply runs: the list is read-only. */
    int (*locked)(void *ctx);
    /* The text of a list with no row, or NULL for the view's own. */
    const char *(*empty)(void *ctx);
    /* 1 in safe mode: the bar says so. */
    int (*safe)(void *ctx);
    /* Whether the rows may not be every module of the card. Read again on every refresh. */
    int (*partial)(void *ctx);
    void (*closed)(void *ctx); /* once, when the view is gone; may be NULL */
    void *ctx;
} browser_source;

/* What a list with no row says (the menu's `empty`): the store's error, or that the card has no module. `store`: 1 read, 2 none, 3 cannot be read, 5 busy, else bad. NULL: the list has rows. */
static inline const char *browser_store_text(uint32_t store, uint32_t modules)
{
    if (store == 2)
        return "NO STORE";
    if (store == 3)
        return "STORE READ ERROR";
    if (store == 5)
        return "STORE BUSY";
    if (store != 1)
        return "BAD STORE";
    return modules == 0 ? "NO MODULES ON CARD" : 0;
}

/* What browser_view_open answers. */
enum {
    BROWSER_OPENED = 1,   /* it opened, or it is open already (nothing changes) */
    BROWSER_REFUSED = 0,  /* no source, or one without a function but `closed` */
    BROWSER_NO_ROOM = -1, /* no memory, no model or no view room */
    BROWSER_TOO_MANY =
        -2 /* more modules than DKRT_SCAN_MAX: the model holds no more, and a cut list is never shown */
};

/* Opens the view on the rows of `src` (copied): BROWSER_OPENED or the reason it did not open. The caller says why. */
int browser_view_open(dk_ui *ui, const browser_source *src);

/* The rows again from the source (after a scan or a change it did not make through the view). Nothing when the view is not open. */
void browser_view_refresh(void);

/* Closes the view; nothing when it is not open. `closed` of the source runs once. */
void browser_view_close(void);

/* 1 while the view is open. */
int browser_view_is_open(void);

#endif
