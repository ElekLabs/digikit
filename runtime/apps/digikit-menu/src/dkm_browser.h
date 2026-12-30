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
    uint8_t mismatch; /* 0 none, 1 saved but not loaded, 2 loaded but not saved */
    uint8_t busy;     /* 0 none, 1 waiting, 2 loading, 3 unloading */
    uint8_t
        settings; /* 1 for a loaded module with a settings page: the right panel offers SETTINGS... */
    uint8_t incompatible; /* 1 when this runtime or device does not load the file */
    uint8_t restart;      /* 1 when the runtime holds the module until a restart */
} dkm_entry;

/* Memory of the module arena, for the browser and for the view that holds it. NULL when it is full. A block is freed once; freeing NULL does nothing. */
void *dkm_mem_alloc(uint32_t bytes);
void dkm_mem_free(void *p);

/* A new, empty browser (NULL when the arena is full), and its end. Closing NULL does nothing. */
dkm_browser *dkm_browser_open(void);
void dkm_browser_close(dkm_browser *b);

/* Replaces the entries with the n at `entries` (at most DKRT_SCAN_MAX of dkrt.h, the model's capacity: the caller refuses more); the cursor stays on the same module (by id), or on the nearest row when that module is gone. */
void dkm_browser_rebuild(dkm_browser *b, const dkm_entry *entries, uint32_t n);

/* Connects the browser to its open view `view` (a `dk_ui_view *` of core/ui): from now on the chords of the screen that has the focus (the list, a panel or the INFO page) go to the view pool
   (`dk_ui_view_set_chords`), so a shortcut never fires on a key the screen acts on. Call it once after dk_ui_view_open; the view's end ends it. */
void dkm_browser_connect(dkm_browser *b, void *view);
/* While an apply runs (`locked`): the list's keys are taken and do nothing, the other keys go on. */
void dkm_browser_set_locked(dkm_browser *b, uint32_t locked);
/* `safe`: the bar at the foot says SAFE MODE: NOT LOADED. */
void dkm_browser_set_safe(dkm_browser *b, uint32_t safe);
/* `partial`: the list may not hold every module of the card; the bar at the foot says MAY NOT SHOW ALL. */
void dkm_browser_set_partial(dkm_browser *b, uint32_t partial);
/* The rows the frame just drawn holds: the list's box and the open panel's box (0 with no panel). The cursor's page (FUNC with UP or DOWN) is that number; call it after each draw. */
void dkm_browser_set_shown(dkm_browser *b, uint32_t list_rows, uint32_t panel_rows);

uint32_t dkm_browser_count(const dkm_browser *b);  /* the rows shown */
uint32_t dkm_browser_cursor(const dkm_browser *b); /* the row the cursor is on */
/* One input event of the view (the fields of dk_input_event; `flags` as the event has them: a key's DK_INPUT_FLAG_* bits) at the block clock reading `now` (dk_time_blocks), through the stock list behaviour: UP and DOWN with their repeats, the level encoder with the stock feel. The answer (the values are the ones of `input_result` in core/menu-list capi.rs: a test of that crate compares them): */
enum {
    DKM_INPUT_UNHANDLED = 0,
    DKM_INPUT_CONSUMED = 1,
    DKM_INPUT_MOVED = 2,
    DKM_INPUT_PICKED = 3,  /* YES released on a row: the cursor's */
    DKM_INPUT_BACK = 4,    /* NO released */
    DKM_INPUT_CHANGED = 5, /* sort or filter changed */
    DKM_INPUT_INFO =
        6, /* INFO chosen in the right panel on the cursor's row: gather its facts and dkm_browser_info_open */
    DKM_INPUT_SETTINGS = 7 /* SETTINGS... chosen there: open the module's page */
};
uint32_t dkm_browser_input(dkm_browser *b, uint32_t now, uint32_t kind, uint32_t control,
                           uint32_t flags, int32_t delta, uint32_t coarse);

/* The status word of an entry for the tall block's top left and the INFO page: static text, or NULL when the module has none to say (a pure decision, in the order of what the user must see first). */
const char *dkm_entry_status(const dkm_entry *e);

/* The sizes of an INFO row's buffers: a value is VALUE_MAX bytes at most, the rows are MAX_ROWS at most, a label fits its own buffer (`info::VALUE_MAX` and `MAX_ROWS` of the Rust crate; a test compares). */
enum { DKM_INFO_ROWS = 11, DKM_INFO_VALUE = 48, DKM_INFO_LABEL = 12 };

/* What the menu knows of one module for its INFO page (`CInfo` of the Rust crate). Each text is NUL ended and need stay valid for the call of dkm_browser_info_open only (the model copies it), or NULL for a fact the menu does not have: the page says `--`. */
typedef struct dkm_info {
    const char *author;
    const char *size; /* the memory the module takes, as text */
    const char *dsp;  /* its share of the DSP when it runs alone */
    const char *cpu;
    const char *needs;  /* NULL or empty: no NEEDS row */
    const char *reason; /* the first short pool, for fit 1; why it is not compatible, for fit 2 */
    uint32_t version;   /* major << 16 | minor << 8 | patch; read when has_version */
    uint8_t has_version;
    uint8_t
        fit; /* 0 fits next to the checked ones, 1 it does not (reason), 2 not compatible with this device */
    uint8_t fit_unknown; /* dkm_selection_fit_unknown: the page says UNKNOWN for a fit of 0 */
    uint8_t traced;      /* the file is a --trace build */
    const char *result;  /* what the boot said of the module, or NULL */
} dkm_info;

/* The INFO page of entry `e` (the cursor's, from DKM_INPUT_INFO) with its facts. It takes the keys until NO closes it; the list and the cursor stay as they were. Opening again replaces the page. */
void dkm_browser_info_open(dkm_browser *b, const dkm_entry *e, const dkm_info *info);
uint32_t dkm_browser_info_is_open(const dkm_browser *b);
uint32_t dkm_browser_info_count(const dkm_browser *b); /* the rows of the page */
uint32_t dkm_browser_info_top(const dkm_browser *b);   /* the first line in the window */
void dkm_browser_info_set_lines(
    dkm_browser *b, uint32_t lines,
    uint32_t
        fit); /* the page's lines on the screen (a wrapped value takes more than one) and the lines it holds: the view says so on every draw */
/* Row `i`: its label and value into the buffers (cut, NUL ended). Returns 1, or 0 for a row past the last. */
uint32_t dkm_browser_info_row(const dkm_browser *b, uint32_t i, char *label, uint32_t label_cap,
                              char *value, uint32_t value_cap);

/* The left panel (SORT and FILTER) and the right panel (LOAD or UNLOAD, INFO). Its pages and keys are the model's; the view draws what these say. */
uint32_t dkm_browser_panel_side(
    const dkm_browser *b); /* 0 no panel open, 1 the left panel, 2 the right panel */
uint32_t dkm_browser_panel_open(const dkm_browser *b);     /* 1 while a panel is open */
uint32_t dkm_browser_panel_checks(const dkm_browser *b);   /* 1 when its rows are check rows */
uint32_t dkm_browser_panel_count(const dkm_browser *b);    /* the rows of the page shown */
uint32_t dkm_browser_panel_selected(const dkm_browser *b); /* the highlighted row */
uint32_t dkm_browser_panel_top(const dkm_browser *b);      /* the first row in the window */
/* The text of panel row `i` into `out` of `cap` bytes (cut, NUL ended): returns its length. */
uint32_t dkm_browser_panel_item(const dkm_browser *b, uint32_t i, char *out, uint32_t cap);
uint32_t dkm_browser_panel_checked(const dkm_browser *b, uint32_t i);
/* The bar's text (safe mode, then what is said of the listing, then the kinds in the filter, then `+n HIDDEN` when the filter hides pending changes) into `out` of `cap` bytes: returns its length, 0 when there is nothing to say and the bar is not shown. */
uint32_t dkm_browser_bar(const dkm_browser *b, char *out, uint32_t cap);
/* 1 when the filter leaves no row on a card that has modules (the view says so; an empty card has its own words). */
uint32_t dkm_browser_empty_result(const dkm_browser *b);
int32_t dkm_browser_entry(
    const dkm_browser *b,
    uint32_t
        row); /* the index in the entries given to rebuild of the module on `row`, or -1 past the last row */

#endif
