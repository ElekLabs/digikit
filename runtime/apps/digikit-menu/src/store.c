/* The module store as the menu knows it: the scan of the .dkm files, the boot's state, the fit verdicts and the pending selection's calls of them (store.h). */
#include <stdint.h>
#include <stddef.h>
#include <dk/platform/ui.h>
#include <dk/shared/limits.h>
#include "dkrt.h"
#include "dkm_apply.h"
#include "browser_view.h"
#include "module_names.h"
#include "say.h"
#include "store.h"
#include "text_builder.h"

/* 0 = not read, 1 = ok, 2 = no store, 3 = read error, 4 = bad store */
uint32_t STORE;
uint32_t NENT;
/* 1 when the file's header says this runtime or device cannot load it. */
uint8_t NOK[MAX_ENT];
/* The sector reads of the last scan (the cost of opening MODULES). */
uint32_t DK_NEEDS_READS;

/* ---- private state ----------------------------------------------------------------------------------------------- */

static DkrtScan g_ent[MAX_ENT];
static DkrtFitOut g_fit;
static DkrtBootInfo g_boot;
static int8_t g_sel_of
    [MAX_ENT]; /* the boot index the runtime holds the row's file name at (dkrt_boot_name; the boot's results and needs are by that index), -1: none */
static int32_t g_selection_error;
/* The last scan as the selection reads it. */
static dkm_scan g_scan;
/* The module files the store held at the last scan (dkm_scan_total). */
static uint32_t g_total;

const DkrtBootInfo *store_boot(void)
{
    return &g_boot;
}

const DkrtScan *store_row(int i)
{
    return &g_ent[i];
}

const DkrtFitOut *store_fit(void)
{
    return &g_fit;
}

int store_boot_index(int i)
{
    return g_sel_of[i];
}

void read_boot(void)
{
    dkrt_boot_info(&g_boot);
}

/* The saved selection as the menu's model reads and writes it: the runtime's paged list, so every path is seen, past the head record's eight too. */
static int32_t saved_count(void *ctx)
{
    (void)ctx;
    return dkrt_selection_count();
}

static int32_t saved_path(void *ctx, uint32_t k, uint8_t *out)
{
    (void)ctx;
    return dkrt_selection_path(k, out);
}

static int32_t saved_begin(void *ctx)
{
    (void)ctx;
    return dkrt_selection_begin(0);
}

static int32_t saved_add(void *ctx, const uint8_t *path)
{
    (void)ctx;
    return dkrt_selection_add(path);
}

static int32_t saved_commit(void *ctx)
{
    (void)ctx;
    return dkrt_selection_commit();
}

/* A lease finds the file without the staging buffer, so it is safe while a job reads a module. */
static int32_t saved_file(void *ctx, const uint8_t *path)
{
    (void)ctx;
    DkrtStoreFile f;
    int32_t id = dkrt_store_lease(path, &f);
    if (id < 0)
        return id;
    dkrt_store_unlease(id);
    return DKRT_OK;
}

static const dkm_saved_list g_saved_list = {
    saved_count, saved_path, saved_begin, saved_add, saved_commit, saved_file, 0};

/* The store path of row i, for the selection and the apply run. */
const uint8_t *path_of(void *ctx, uint32_t i)
{
    (void)ctx;
    return g_ent[i].path;
}

/* g_sel_of: the runtime holds each boot index under a file name (dkrt_boot_name), which follows a live load and unload; the rows are matched by it. */
static void map_boot_names(void)
{
    for (uint32_t i = 0; i < MAX_ENT; i++)
        g_sel_of[i] = -1;
    uint32_t n = g_boot.count > DKRT_BOOT_ROWS ? DKRT_BOOT_ROWS : g_boot.count;
    for (uint32_t k = 0; k < n; k++) {
        uint8_t nm[BOOT_NAME_LEN];
        if (dkrt_boot_name(k, nm) != DKRT_OK || !nm[0])
            continue;
        for (uint32_t i = 0; i < NENT; i++)
            if (leaf_is(g_ent[i].path, nm))
                g_sel_of[i] = (int8_t)k;
    }
}

/* The count of a card with more files than the list holds goes on a few card reads a UI pass, while MODULES is open: the view then shows what it found. */
static void count_poll(void)
{
    if (browser_view_is_open() && dkm_scan_count_step())
        return;
    dkrt_poll_remove((uintptr_t)count_poll);
    g_total = dkm_scan_total();
    browser_view_refresh();
}

/* Scans the store: the runtime lists the .dkm files under modules/ with their header verdict, needs and loaded state. The pending selection starts again from the saved one. */
void scan_store(void)
{
    static uint8_t loaded[MAX_ENT];
    dkm_selection *sel = dkm_selection_get();
    NENT = 0;
    for (uint32_t i = 0; i < MAX_ENT; i++) {
        loaded[i] = 0;
        NOK[i] = 0;
    }
    g_selection_error = dkm_selection_read(sel, &g_saved_list);
    int32_t n = dkrt_scan(g_ent, MAX_ENT);
    g_scan.count = 0;
    g_total = dkm_scan_total();
    if (n < 0) {
        STORE = n == DKRT_E_NOT_FOUND ? 2 : n == DKRT_E_READ ? 3 : 4;
        dkm_selection_unread(sel);
        return;
    }
    NENT = (uint32_t)n;
    STORE = 1;
    for (uint32_t i = 0; i < NENT; i++) {
        uint32_t f = g_ent[i].flags;
        if (!(f & DKRT_SCAN_COMPAT))
            NOK[i] = 1;
        if (f & DKRT_SCAN_LOADING)
            loaded[i] = 2;
        else if (f & DKRT_SCAN_LOADED)
            loaded[i] = 1;
    }
    DK_NEEDS_READS = dkrt_scan_reads();
    g_scan.count = NENT;
    g_scan.path = path_of;
    g_scan.loaded = loaded;
    dkm_selection_load(sel, &g_scan);
    if (g_selection_error != DKRT_OK)
        STORE = 3;
    map_boot_names();
    if (g_total == DKM_UNKNOWN)
        dkrt_poll_add((uintptr_t)count_poll); /* a full table leaves the total unknown */
}

uint32_t store_listing(void)
{
    if (g_total == DKM_UNKNOWN)
        return DKM_LIST_UNKNOWN;
    return g_total > NENT ? DKM_LIST_CUT : DKM_LIST_WHOLE;
}

/* The runtime judges which of the entries fit next to the `ticked` ones. A refused plan (more pools than the ledger holds) leaves no verdict of an earlier call: every row is
   marked as not fitting, with the reason, and the line is empty. */
void fit_into(const uint8_t *ticked)
{
    if (dkrt_fit(g_ent, NENT, ticked, &g_fit) == 0)
        return;
    g_fit.count = NENT;
    for (uint32_t k = 0; k < DKRT_SCAN_MAX; k++) {
        DkrtFitRow *r = &g_fit.rows[k];
        r->wont = 1;
        r->short_owner = r->short_name = r->short_need = r->short_free = 0;
        copy_text(r->reason, DKRT_FIT_REASON, "TOO MANY POOLS");
        copy_text(r->brief, DKRT_FIT_BRIEF, "POOLS");
        copy_text(r->mem, DKRT_FIT_MEM, "");
    }
    copy_text(g_fit.line, DKRT_FIT_LINE, "");
}

/* Which modules fit next to the checked ones. */
void refit(void)
{
    fit_into(dkm_selection_ticked(dkm_selection_get()));
}

int wont(int i)
{
    return g_fit.rows[i].wont != 0;
}

static void row_name(int i, int max, txt *t)
{
    path_name(g_ent[i].path, max, t);
}

/* What the selection says of module i. */
uint32_t entry_state(int i, dkm_entry *e)
{
    const uint8_t *path = g_ent[i].path;
    return dkm_selection_entry(dkm_selection_get(), dkm_apply_get(), (uint32_t)i,
                               (const char *)path, (uint32_t)path_len(path, 63), e);
}

static void refuse(int row, const char *what, const char *why)
{
    txt title;
    t_init(&title);
    row_name(row, 10, &title);
    t_c(&title, ' ');
    t_s(&title, what);
    say(title.b, why, 0);
}

/* Why a module that does not fit, or that this runtime or device cannot load, stays unchecked. */
static void refuse_fit(int row)
{
    if (NOK[row]) {
        refuse(row, "NOT COMPATIBLE", "WRONG DEVICE OR RUNTIME");
    } else {
        txt why;
        t_init(&why);
        t_b(&why, g_fit.rows[row].reason, DKRT_FIT_REASON);
        refuse(row, "DOES NOT FIT", why.b);
    }
}

/* Does module `ctx` fit next to the others with the ticks `ticked`? One this runtime or device cannot load never does. */
static int32_t fits(void *ctx, const uint8_t *ticked)
{
    int row = (int)(uintptr_t)ctx;
    if (NOK[row])
        return 0;
    fit_into(ticked);
    return !wont(row);
}

/* Checks or unchecks a module. One that does not fit next to the checked ones, that this runtime or device cannot load, or whose path is too long to be saved, stays unchecked and a dialog says why. */
void set_tick(int row)
{
    if (dkm_apply_running(dkm_apply_get())) /* the list is read-only until the run ends */
        return;
    if (g_selection_error != DKRT_OK) {
        fail_text("SELECTION READ ERROR", g_selection_error);
        return;
    }
    if (row < 0 || row >= (int)NENT)
        return;
    uint32_t done =
        dkm_selection_toggle(dkm_selection_get(), (uint32_t)row, fits, (void *)(uintptr_t)row);
    if (done == DKM_TOGGLE_DOES_NOT_FIT)
        refuse_fit(row);
    else if (done == DKM_TOGGLE_PATH_TOO_LONG)
        refuse(row, "NOT SELECTABLE", "PATH TOO LONG");
    refit(); /* the TOO BIG words are of the ticks as they are now, not of a tried or an older set */
}

/* Saves the pending selection (dkm_selection_save). */
int32_t write_selection(void)
{
    return dkm_selection_save(dkm_selection_get(), &g_scan, &g_saved_list);
}
