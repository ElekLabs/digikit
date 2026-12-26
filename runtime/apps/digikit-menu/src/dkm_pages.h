/* dkm_pages.h: the rows and the view state of the DIGIKIT root, ABOUT, HEALTH and MEMORY, as the system package defines them. Which rows there are, their order and their words are Rust
   (`dkrt-menu-list`: about.rs, health.rs, memory.rs, root.rs, page.rs); the menu fills the facts and draws. Package-internal, not part of the runtime's ABI; hand-written. */
#ifndef DKM_PAGES_H
#define DKM_PAGES_H
#include <stdint.h>
#include "dkrt.h"
#include "dkm_row.h"

enum { DKM_ROOT_TEXT = 24, DKM_UNLISTED_NAME = 24, DKM_UNLISTED_RESULT = 28 };

/* What the menu knows for ABOUT. */
typedef struct dkm_about {
    const char *version; /* digikit's */
    const char *safe;    /* why safe mode is on, NULL when it is not */
    const DkrtDiag *diag;
    /* The boot's `k`th module with no file on the card: its name and what the boot said of it, into buffers of DKM_UNLISTED_NAME and _RESULT bytes; 0 past the last. */
    uint32_t (*unlisted)(const void *ctx, uint32_t k, char *name, char *result);
    const void *ctx;
    uint32_t unlisted_count; /* the boot modules with no file: `unlisted` takes 0 up to this */
    uint32_t runtime, boot_loaded, boot_count, modules_loaded;
    uint32_t free; /* bytes of the module arena */
    uint32_t selection_error;
} dkm_about;

/* Row `i` of a page into `out`, when there is one; returns the rows the page has. ABOUT puts what is wrong first. */
uint32_t dkm_about_row(const dkm_about *facts, uint32_t i, dkm_row *out);
uint32_t dkm_health_row(const DkrtHealth *h, uint32_t i, dkm_row *out);
uint32_t dkm_memory_row(const DkrtPool *pools, uint32_t count, uint32_t arena_free, uint32_t i,
                        dkm_row *out);

/* The view state of one page: the root's cursor or a page's scroll position. */
typedef struct dkm_page dkm_page;
enum { DKM_PAGE_MENU = 0, DKM_PAGE_SCROLL = 1 };
enum { DKM_PAGE_UNHANDLED = 0, DKM_PAGE_CONSUMED = 1, DKM_PAGE_PICKED = 2, DKM_PAGE_BACK = 3 };
dkm_page *dkm_page_open(uint32_t kind);
void dkm_page_close(dkm_page *p);
void dkm_page_connect(dkm_page *p, void *view);
/* The frame's rows and the rows its box holds. */
void dkm_page_set_rows(dkm_page *p, uint32_t rows, uint32_t fit);
uint32_t dkm_page_cursor(const dkm_page *p);
uint32_t dkm_page_top(const dkm_page *p);
uint32_t dkm_page_input(dkm_page *p, uint32_t now, uint32_t kind, uint32_t control, uint32_t flags,
                        int32_t delta, uint32_t coarse, uint32_t *row);

/* The root's rows: the fixed ones and one for each row of the module registry, by name; `safe` as above. */
enum {
    DKM_ROOT_SAFE = 0,
    DKM_ROOT_ABOUT = 1,
    DKM_ROOT_HEALTH = 2,
    DKM_ROOT_MEMORY = 3,
    DKM_ROOT_MODULES = 4,
    DKM_ROOT_SHORTCUTS = 5,
    DKM_ROOT_MODULE = 6
};
typedef struct dkm_root dkm_root;
/* A block of dkm_mem_alloc, the caller's to free, or NULL. */
dkm_root *dkm_root_open(const char *safe);
/* Reads the rows again when the registry changed, and moves the page's cursor with its row. */
void dkm_root_sync(dkm_root *r, dkm_page *p);
uint32_t dkm_root_count(const dkm_root *r);
/* The first module row, 0 when there is none. */
uint32_t dkm_root_line(const dkm_root *r);
void dkm_root_row(const dkm_root *r, uint32_t i, char out[DKM_ROOT_TEXT]);
/* A DKM_ROOT_*. */
uint32_t dkm_root_action(const dkm_root *r, uint32_t row);
/* Opens the page of module row `row`: 0, or the code of a refusal to tell the user. */
int32_t dkm_root_pick(dkm_root *r, uint32_t row);

#endif
