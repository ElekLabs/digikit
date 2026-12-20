/* dkm_browser.h: the model behind the MODULES browser view, as the system package defines it. The model is Rust (`dkrt-menu-list`, `Browser`): it owns the sort, the visible rows
   and the cursor, and decides nothing the screen draws. These functions are package-internal (defined in `core/runtime` `package/menu_link.rs` by `dkrt_menu_list::export_c_api!`);
   they are not part of the runtime's ABI and no module links them. Hand-written; the data is generated (`dk/shared/module_words.h`). */
#ifndef DKM_BROWSER_H
#define DKM_BROWSER_H
#include <stdint.h>

typedef struct dkm_browser dkm_browser; /* opaque: one browser, from dkm_browser_open */

/* One module as the model sees it (`CEntry` of the Rust crate). The texts are not copied: they stay valid until the next dkm_browser_rebuild or dkm_browser_close. */
typedef struct dkm_entry {
    const char *id; /* the identity, for example the store path; two modules never share one */
    uint32_t id_len;
    const char *name; /* the label the list sorts by */
    uint32_t name_len;
    uint8_t category; /* a DK_MODULE_CATEGORY_* value */
    uint8_t loaded;
    uint8_t pending; /* 0 none, 1 a load is pending, 2 an unload is pending */
    uint8_t unmet;   /* a hard service need is unmet: the model does not list the module */
    uint8_t too_big;
} dkm_entry;

/* Memory of the module arena, for the browser and for the view that holds it. NULL when it is full. A block is freed once; freeing NULL does nothing. */
void *dkm_mem_alloc(uint32_t bytes);
void dkm_mem_free(void *p);

/* A new, empty browser (NULL when the arena is full), and its end. Closing NULL does nothing. */
dkm_browser *dkm_browser_open(void);
void dkm_browser_close(dkm_browser *b);

/* Replaces the entries with the n at `entries` (at most DKRT_SCAN_MAX of dkrt.h, the model's capacity: the caller refuses more); the cursor stays on the same module (by id), or on the nearest row when that module is gone. */
void dkm_browser_rebuild(dkm_browser *b, const dkm_entry *entries, uint32_t n);

uint32_t dkm_browser_count(const dkm_browser *b);  /* the rows shown */
uint32_t dkm_browser_cursor(const dkm_browser *b); /* the row the cursor is on */
/* One input event of the view (the fields of dk_input_event; `flags` as the event has them: a key's DK_INPUT_FLAG_* bits) at the block clock reading `now` (dk_time_blocks), through the stock list behaviour: UP and DOWN with their repeats, the level encoder with the stock feel. The answer (the values are the ones of `input_result` in core/menu-list capi.rs: a test of that crate compares them): */
enum {
    DKM_INPUT_UNHANDLED = 0,
    DKM_INPUT_CONSUMED = 1,
    DKM_INPUT_MOVED = 2,
    DKM_INPUT_PICKED = 3, /* YES released on a row: the cursor's */
    DKM_INPUT_BACK = 4    /* NO released */
};
uint32_t dkm_browser_input(dkm_browser *b, uint32_t now, uint32_t kind, uint32_t control,
                           uint32_t flags, int32_t delta, uint32_t coarse);
int32_t dkm_browser_entry(
    const dkm_browser *b,
    uint32_t
        row); /* the index in the entries given to rebuild of the module on `row`, or -1 past the last row */

#endif
