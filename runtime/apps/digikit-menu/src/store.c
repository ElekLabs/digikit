/* The module store as the menu knows it: the scan of the .dkm files, the boot's state, the fit verdicts and the pending selection's calls of them (store.h). */
#include <stdint.h>
#include <stddef.h>
#include <dk/platform/ui.h>
#include <dk/shared/limits.h>
#include "dkrt.h"
#include "dkm_apply.h"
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

/* The saved selection, matched against the rows: a 1 for each path the store still has. */
static void load_selection(uint8_t *saved)
{
    int32_t count =
        dkrt_selection_count(); /* every path of the saved selection, past the head record's eight too */
    g_selection_error = count < 0 ? count : DKRT_OK;
    if (g_selection_error != DKRT_OK) {
        STORE = 3;
        return;
    }
    for (uint32_t k = 0; k < (uint32_t)count; k++) {
        uint8_t p[DKRT_SEL_PATH];
        int32_t r = dkrt_selection_path(k, p);
        if (r !=
            DKRT_OK) { /* a part of the selection is as bad as none: a save would drop the rest */
            g_selection_error = r;
            STORE = 3;
            return;
        }
        int l = path_len(p, DKRT_SEL_PATH - 1);
        for (uint32_t i = 0; i < NENT; i++) {
            const uint8_t *q = g_ent[i].path;
            if (path_len(q, 63) != l)
                continue;
            int same = 1;
            for (int c = 0; c < l; c++)
                same &= q[c] == p[c];
            if (same)
                saved[i] = 1;
        }
    }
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

/* Scans the store: the runtime lists the .dkm files under modules/ with their header verdict, needs and loaded state. The pending selection starts again from the saved one. */
void scan_store(void)
{
    static uint8_t saved[MAX_ENT], loaded[MAX_ENT];
    dkm_selection *sel = dkm_selection_get();
    NENT = 0;
    for (uint32_t i = 0; i < MAX_ENT; i++) {
        saved[i] = 0;
        loaded[i] = 0;
        NOK[i] = 0;
    }
    int32_t n = dkrt_scan(g_ent, MAX_ENT);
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
    load_selection(saved);
    if (g_selection_error == DKRT_OK)
        dkm_selection_load(sel, NENT, saved, loaded);
    else
        dkm_selection_unread(sel);
    map_boot_names();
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

static void refuse(int row, const char *what)
{
    txt title;
    t_init(&title);
    row_name(row, 10, &title);
    t_c(&title, ' ');
    t_s(&title, what);
    if (NOK[row]) {
        say(title.b, "WRONG DEVICE OR RUNTIME", 0);
    } else {
        txt why;
        t_init(&why);
        t_b(&why, g_fit.rows[row].reason, DKRT_FIT_REASON);
        say(title.b, why.b, 0);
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

/* Checks or unchecks a module. One that does not fit next to the checked ones, or that this runtime or device cannot load, stays unchecked and a dialog says why. */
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
    if (!dkm_selection_toggle(dkm_selection_get(), (uint32_t)row, fits, (void *)(uintptr_t)row))
        refuse(row, NOK[row] ? "NOT COMPATIBLE" : "DOES NOT FIT");
    refit(); /* the TOO BIG words are of the ticks as they are now, not of a tried or an older set */
}

const uint8_t *path_of(void *ctx, uint32_t i)
{
    (void)ctx;
    return g_ent[i].path;
}

/* Writes the ticked modules as the saved selection: the paged API, so the draft holds every ticked row, however many (the runtime's memory bounds it, not the head record's eight paths). */
int32_t write_selection(void)
{
    const dkm_selection *sel = dkm_selection_get();
    int32_t r = dkrt_selection_begin(0);
    for (uint32_t i = 0; r == DKRT_OK && i < NENT; i++) {
        if (dkm_selection_is_ticked(sel, i)) {
            const uint8_t *p = g_ent[i].path;
            if (path_len(p, 63) < DKRT_SEL_PATH)
                r = dkrt_selection_add(p);
        }
    }
    if (r == DKRT_OK)
        r = dkrt_selection_commit();
    return r;
}
