/* dkm_pages.h: the rows and the view state of the DIGIKIT root, ABOUT, HEALTH and MEMORY, as the system package defines them. Which rows there are, their order and their words are Rust
   (`dkrt-menu-list`: about.rs, health.rs, memory.rs, root.rs, page.rs); the menu fills the facts and draws. Package-internal, not part of the runtime's ABI; hand-written. */
#ifndef DKM_PAGES_H
#define DKM_PAGES_H
#include <stdint.h>
#include "dkrt.h"

enum {
    DKM_ROOT_ROWS = 5,
    DKM_ROOT_TEXT = 24,
    DKM_ABOUT_PROBLEMS = 24,
    DKM_ABOUT_PROBLEM = 48,
    DKM_ABOUT_ROWS = 6,
    DKM_ABOUT_LABEL = 12,
    DKM_ABOUT_VALUE = 20,
    DKM_GAUGE_LABEL = 20,
    DKM_GAUGE_VALUE = 16
};

/* A module of this boot with no file on the card: its name and what the boot said of it. */
typedef struct dkm_unlisted {
    char name[24];
    char result[28];
} dkm_unlisted;

/* What the menu knows for ABOUT. */
typedef struct dkm_about {
    const char *version; /* digikit's */
    const char *safe;    /* why safe mode is on, NULL when it is not */
    const DkrtDiag *diag;
    const dkm_unlisted *unlisted;
    uint32_t unlisted_count;
    uint32_t runtime, boot_loaded, boot_count, modules_loaded;
    uint32_t free; /* bytes of the module arena */
    uint32_t selection_error;
} dkm_about;

typedef struct dkm_about_page {
    uint32_t problem_count;
    char problem[DKM_ABOUT_PROBLEMS][DKM_ABOUT_PROBLEM];
    char label[DKM_ABOUT_ROWS][DKM_ABOUT_LABEL];
    char value[DKM_ABOUT_ROWS][DKM_ABOUT_VALUE];
} dkm_about_page;

/* One row of HEALTH or MEMORY: a bar of `level` in `max` when `max` is not 0. */
typedef struct dkm_gauge {
    char label[DKM_GAUGE_LABEL];
    char value[DKM_GAUGE_VALUE];
    uint32_t level, max;
} dkm_gauge;

void dkm_about_rows(const dkm_about *facts, dkm_about_page *out);
/* Line `i` of the page as one text (problems first) into `out` of DKM_ABOUT_PROBLEM bytes; 0 past the last. */
uint32_t dkm_about_line(const dkm_about_page *page, uint32_t i, char *out);
uint32_t dkm_health_rows(const DkrtHealth *h, dkm_gauge *out, uint32_t cap);
uint32_t dkm_memory_rows(const DkrtPool *pools, uint32_t count, uint32_t arena_free, dkm_gauge *out,
                         uint32_t cap);

/* The root's rows and what YES on one asks for; `safe` as above. */
enum {
    DKM_ROOT_SAFE = 0,
    DKM_ROOT_ABOUT = 1,
    DKM_ROOT_HEALTH = 2,
    DKM_ROOT_MEMORY = 3,
    DKM_ROOT_MODULES = 4
};
uint32_t dkm_root_rows(const char *safe, char out[DKM_ROOT_ROWS][DKM_ROOT_TEXT]);
uint32_t dkm_root_action(const char *safe, uint32_t row);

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

#endif
