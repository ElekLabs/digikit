/* core/digikit-menu: SETTINGS > DIGIKIT, written in C on <dk/platform/ui.h> (core/ui draws it with the firmware's own views).
 *
 * DIGIKIT is a menu: ABOUT, HEALTH and MEMORY (text pages), and MODULES, the browser view (browser_view.h): one row per .dkm file of the store. The check mark of a row means "loaded"; it
 * starts from the saved selection. RIGHT opens the side panel (LOAD or UNLOAD, SETTINGS... for a loaded module that has a menu function, INFO). The check mark is the only on/off of a module.
 * Nothing is saved until NO leaves the list with changes pending and APPLY n CHANGES? is answered with YES. The change then runs live: the selection is saved, the unloads are queued and then the
 * loads (dkrt_live, one job at a time; the module of the running job reads LOADING or UNLOADING), and the store is scanned again after each job. A job the runtime refuses or that fails ends the
 * run with "<NAME> NOT APPLIED" and RESTART TO APPLY?. A restart is direct only to leave safe mode (APPLY & RESTART?).
 *
 * The rules of the pending selection and of a run are Rust (dkm_apply.h); the runtime does the work: dkrt_scan (the files, their needs), dkrt_fit (what fits next to the checked ones) and the
 * selection, live and restart calls. This file makes those calls, asks the questions and builds the screens.
 *
 * The globals without static are read by the proofs (tools/coldfire/digikit_menu_proof.py and the pk_digikit_* tools) by name.
 * The module links without memcpy and memset: no struct copies, no aggregate initialisers of large objects. */
#include <stdint.h>
#include <stddef.h>
#include <dk/platform/ui.h>
#include <dk_ui_core.h>
#include <dk/platform/ui_text.h>
#include <dk/shared/limits.h>
#include <dk/shared/module_words.h>
#include "dkrt.h"
#include "browser_view.h"
#include "dkm_apply.h"

#define MAX_ENT DKRT_SCAN_MAX

/* ---- state read by the proofs ---------------------------------------------------------------------------------------- */

/* 0 = not read, 1 = ok, 2 = no store, 3 = read error, 4 = bad store */
uint32_t STORE;
uint32_t NENT;
/* 1 when the file's header says this runtime or device cannot load it. */
uint8_t NOK[MAX_ENT];
/* Rows of the MEMORY page: one for each pool that has a menu label (the core pools and the pools of the loaded services). The ledger holds at most DKRT_POOL_MAX pools, so every pool has a row. */
#define MEM_ROWS DKRT_POOL_MAX
/* Diagnostic previews (first 23 bytes of each label) and row counts. */
uint8_t DK_ABOUT[24][24];
uint32_t DK_ABOUT_N;
uint8_t DK_MEM[MEM_ROWS][24];
uint32_t DK_MEM_N;
uint8_t DK_LINES[12][24];
/* The last dialog the menu opened: title, text and how many were opened. */
uint8_t DK_POPUP[48];
uint8_t DK_POPUP_TEXT[48];
uint32_t DK_POPUPS;
/* The sector reads of the last scan (the cost of opening MODULES). */
uint32_t DK_NEEDS_READS;
DkrtHealth DK_HEALTH;
/* The HEALTH page's menu (a core/ui object: its Menu view is the pointer at +4); the health proof reads the view's own flags. */
dk_ui_menu *DK_HEALTH_MENU;
uint32_t DK_REDRAWS;
uint32_t DK_POLLS;

/* ---- private state --------------------------------------------------------------------------------------------------- */

static DkrtScan g_ent[MAX_ENT];
static DkrtFitOut g_fit;
static DkrtBootInfo g_boot;
static int8_t g_sel_of
    [MAX_ENT]; /* the boot index the runtime holds the row's file name at (dkrt_boot_name; the boot's results and needs are by that index), -1: none */
static int32_t g_selection_error;
static uint32_t g_safe_shown, g_seen, g_last, g_calls;
static dk_ui_menu *g_main, *g_about, *g_mem;
static dk_ui *g_ui; /* core/ui's handle (dk_ui_core_handle), set at the first open */

/* The settings menu of each loaded module that has a menu function, by the module's index in dkrt_module order. Each is built the first
   time the user opens it and kept. The page holds no row of the module once it is left (the module's menu function runs only while the page is open), so this menu keeps no pointer into the module's code then, and while it is open it holds the module (g_set_hold: dkrt_menu_built, then dkrt_menu_release), so the runtime does not unload or reload the module under its rows;
   a menu object that the module builds itself (dk_ui_menu_new in its menu function) is detached by core/ui when its module unloads (menu_owners.h) and holds the module for no reload. The index of a module changes when another module is unloaded, so the cache is dropped then (panel_settings). */
#define MAX_SET 16
#define NAME_ROW 32 /* a module name (31 characters at most) without its author */
/* Calls the module's menu function (dk_module.menu) at address a (DkrtModule.menu) with the module's ctx (DkrtModule.ctx) and the menu to fill: menu(ctx, menu).
   The host tests, where an address is wider than 32 bits, define their own. */
#ifndef DK_CALL_MENU
#define DK_CALL_MENU(a, c, m)                                                                      \
    ((void (*)(void *, dk_ui_menu *))(uintptr_t)(a))((void *)(uintptr_t)(c), (m))
#endif
/* The cache slot of a module's settings menu is named by the module's store path (g_set_path), not by its index in dkrt_module order, which moves when
   another module is unloaded. A menu is never freed: a slot is built once. */
static dk_ui_menu *g_set[MAX_SET];
static uint8_t g_set_path[MAX_SET][64];
static uint8_t g_set_open
    [MAX_SET]; /* 1 while the page was opened and not yet released: only then does its fill call the module */
/* The address of the module's `menu` function that the open page holds (dkrt_menu_built), 0: none. While the page is open its rows point into the module's code, so the
   runtime refuses to unload or reload the module (E_RELOAD_MENUS); settings_release gives the hold back when the page is left. */
static uintptr_t g_set_hold[MAX_SET];
static char g_set_title[MAX_SET][NAME_ROW];
static dk_ui_menu_desc g_set_desc[MAX_SET];

#define BOOT_NAME_LEN 28 /* bytes of dkrt_boot_name's output */

/* ---- text ------------------------------------------------------------------------------------------------------------ */

typedef struct txt {
    char b[DK_UI_LIST_TEXT];
    int n;
} txt;

static void t_init(txt *t)
{
    t->n = 0;
    t->b[0] = 0;
}

static txt *t_c(txt *t, char c)
{
    if (c && t->n < (int)sizeof t->b - 1) {
        t->b[t->n++] = c;
        t->b[t->n] = 0;
    }
    return t;
}

static txt *t_s(txt *t, const char *s)
{
    while (*s)
        t_c(t, *s++);
    return t;
}

static txt *t_b(txt *t, const uint8_t *s, int max)
{
    for (int i = 0; i < max && s[i]; i++)
        t_c(t, (char)s[i]);
    return t;
}

/* The name of a missing module as the runtime keeps it (usb-bulk), in upper case. */
static txt *t_needs(txt *t, const uint8_t *s)
{
    for (int i = 0; i < DKRT_NEEDS_LEN && s[i]; i++)
        t_c(t, (char)(s[i] >= 'a' && s[i] <= 'z' ? s[i] - 32 : s[i]));
    return t;
}

static txt *t_num(txt *t, uint32_t v)
{
    char tmp[10];
    int k = 0;
    do {
        tmp[k++] = (char)('0' + v % 10);
        v /= 10;
    } while (v);
    while (k)
        t_c(t, tmp[--k]);
    return t;
}

static txt *t_int(txt *t, int32_t v)
{
    if (v < 0) {
        t_c(t, '-');
        return t_num(t, (uint32_t)(-v));
    }
    return t_num(t, (uint32_t)v);
}

static char upper(char c)
{
    return c >= 'a' && c <= 'z' ? (char)(c - 32) : c;
}

static char lower(char c)
{
    return c >= 'A' && c <= 'Z' ? (char)(c + 32) : c;
}

/* Copies a row's text into a 24-byte proof array. */
static void keep(uint8_t *dst, const char *s)
{
    int n = 0;
    while (n < 23 && s[n]) {
        dst[n] = (uint8_t)(s[n] == DK_UI_PAD ? ' ' : s[n]);
        n++;
    }
    while (n < 24)
        dst[n++] = 0;
}

static void copy_text(uint8_t *dst, int max, const char *s)
{
    int n = 0;
    while (n < max - 1 && s[n]) {
        dst[n] = (uint8_t)s[n];
        n++;
    }
    while (n < max)
        dst[n++] = 0;
}

/* ---- the runtime's result texts -------------------------------------------------------------------------------------- */

/* A short text (upper case, at most 14 characters) for each runtime result code, one table per owner range: the loader's -1..-19,
   the registry's -20..-29, the DSP loader's -30..-39, boot-time loading's -40..-49. A code without text shows as ERROR n. */
static const char *const text_runtime[20] = {
    "OK",
    "NOT FOUND",
    "BAD STORE",
    "READ ERROR",
    "BAD SHA",
    "BAD FORMAT",
    "RUNTIME OLD",
    "NO IMPORT",
    "NO MEMORY",
    "INIT FAILED",
    "ALREADY LOADED",
    "SLOT TAKEN",
    "BUSY",
    "TOO BIG",
    "TABLE FULL",
    "",
    "",
    "",
    "",
    "",
};
static const char *const text_registry[10] = {
    "NO REGISTRY", "OTHER DEVICE", "BAD TYPE", "TYPE USED", "NO PARAM ROW",
    "NO PAGE ROW", "TYPE IN USE",  "BAD ID",   "OVER USES", "FX ID TWICE",
};
static const char *const text_dsp[10] = {
    "NO DSP LINK",
    "BAD DSP CODE",
    "DSP IMPORT",
    "NO DSP SPACE",
    "NO VOICE ROW",
    "DSP XFER",
    "OTHER DEVICE",
    "BAD VOICE TYPE",
    "",
    "",
};
static const char *const text_boot[10] = {
    "BAD PATH",        "TOO MANY",     "WRITE FAILED", "CARD BUSY",     "SAFE MODE",
    "RESTART TO LOAD", "OUT OF RANGE", "READ ONLY",    "OTHER RUNTIME", "TABLE BAD",
};
/* The boot plan and the declarations: -73..-79 (E_MISSING, E_DECL_FULL, E_PLAN_KIND, E_PLAN_OWNER, E_PLAN_KEY, E_PLAN_FIT, E_DECL_KIND). */
static const char *const text_plan[7] = {
    "NO SERVICE", "TOO MANY CALLS", "NO OWNER", "TWO OWNERS", "KEY TWICE", "NO FIT", "BAD KIND",
};

/* The live job's refusals, -83..-87 (E_RELOAD_PLAYING, E_RELOAD_MENUS, E_RELOAD_ROUTED, E_RELOAD_KEYS, E_RELOAD_RETAINED). */
static const char *const text_live[5] = {
    "STOP PLAYBACK", "HAS MENUS", "ON AN FX ROUTE", "KEYS CHANGED", "RESTART DEVICE",
};

static void status_text(txt *t, int32_t code)
{
    uint32_t k = code < 0 ? (uint32_t)(-code) : (uint32_t)code;
    const char *known = "";
    if (code >= 0)
        known = "";
    else if (k < 20)
        known = text_runtime[k];
    else if (k < 30)
        known = text_registry[k - 20];
    else if (k < 40)
        known = text_dsp[k - 30];
    else if (k < 50)
        known = text_boot[k - 40];
    else if (k == 53) /* E_STATE of the protocol: an upload is open */
        known = "UPLOAD OPEN";
    else if (k >= 73 && k < 80)
        known = text_plan[k - 73];
    else if (k >= 83 && k < 88)
        known = text_live[k - 83];
    if (!known[0]) {
        t_s(t, "ERROR ");
        t_int(t, code);
    } else {
        t_s(t, known);
    }
}

/* Pools the runtime reports at a time: a page of dkrt_capacity. */
#define POOL_PAGE 8

/* The menu label of the pool (owner, name) as the runtime reports it, without the padding, or POOL for a pool with none: for "REFUSED FULL <name>". Walks the pages of dkrt_capacity. */
static void pool_name(txt *t, uint32_t owner, uint32_t name)
{
    DkrtPool pools[POOL_PAGE];
    uint32_t at = 0;
    for (;;) {
        uint32_t n = dkrt_capacity(pools, at, POOL_PAGE);
        if (n == 0)
            break;
        for (uint32_t k = 0; k < n; k++) {
            if (pools[k].owner != owner || pools[k].name != name || pools[k].label[0] == 0)
                continue;
            uint32_t len = 4;
            while (len > 0 && pools[k].label[len - 1] == ' ')
                len--;
            for (uint32_t i = 0; i < len; i++)
                t_c(t, (char)pools[k].label[i]);
            return;
        }
        at += n;
    }
    t_s(t, "POOL");
}

/* The text of a module's state and result at boot (the runtime's DkrtBootInfo.states, .results, .needs and .detail of that selection index):
   OK, LOADING (the DSP part is still going), UNLOADED (taken down at run time), REFUSED <reason> (the boot plan refused it; E_PLAN_FIT names the pool that is full by its label), NEEDS <module>
   when the load failed because a module it imports from is not in the image, or the code's text. A refusal has no "- " lead: the row is 23 characters. */
static void result_text(txt *t, uint32_t state, int32_t code, const uint8_t *needs,
                        const uint32_t *detail)
{
    if (state == DKRT_STATE_REFUSED) {
        t_s(t, "REFUSED ");
        if (code == DKRT_E_PLAN_FIT && detail[1] != 0) {
            t_s(t, "FULL ");
            pool_name(t, detail[0], detail[1]);
        } else {
            status_text(t, code);
        }
        return;
    }
    if (state == DKRT_STATE_UNLOADED) {
        t_s(t,
            "- UNLOADED"); /* taken down at run time: its result word is 0, which must not read OK */
        return;
    }
    t_s(t, "- ");
    if (code == 1)
        t_s(t, "LOADING");
    else if (code == 0)
        t_s(t, "OK");
    else if (code == DKRT_E_IMPORT && needs[0]) {
        t_s(t, "NEEDS ");
        t_needs(t, needs);
    } else
        status_text(t, code);
}

static void safe_reason(txt *t, uint32_t reason)
{
    // a table, not an if chain: six dense values become a jump table, which is data in the code
    static const char *const why[7] = {"UNKNOWN",     "2 BAD BOOTS", "KEY HELD",   "REQUESTED",
                                       "DSP STOPPED", "CPU PANIC",   "READ FAILED"};
    _Static_assert(DKRT_SAFE_COUNTER == 1 && DKRT_SAFE_KEY == 2 && DKRT_SAFE_FLAG == 3 &&
                       DKRT_SAFE_DSP == 4 && DKRT_SAFE_PANIC == 5 && DKRT_SAFE_READ == 6,
                   "why[] follows the DKRT_SAFE_* values");
    t_s(t, reason < 7 ? why[reason] : why[0]);
}

/* The file name of a path, upper case, at most max characters: from the end, or with head the first ones. */
static void name_of(const uint8_t *p, int len, int max, int head, txt *t)
{
    int start = 0;
    for (int k = 0; k < len; k++)
        if (p[k] == '/')
            start = k + 1;
    int n = len - start;
    if (n > max) {
        if (!head)
            start += n - max;
        n = max;
    }
    for (int k = 0; k < n; k++)
        t_c(t, upper((char)p[start + k]));
}

static int path_len(const uint8_t *p, int max)
{
    int n = 0;
    while (n < max && p[n])
        n++;
    return n;
}

static int stem_len(const uint8_t *p)
{
    int l = path_len(p, 63);
    if (l > 4 && p[l - 4] == '.' && lower((char)p[l - 3]) == 'd' && lower((char)p[l - 2]) == 'k' &&
        lower((char)p[l - 1]) == 'm')
        l -= 4;
    return l;
}

/* Short titles keep both ends of the module name. */
static void path_name(const uint8_t *p, int max, txt *t)
{
    txt full;
    t_init(&full);
    name_of(p, stem_len(p), 63, 1, &full);
    if (full.n <= max) {
        t_s(t, full.b);
        return;
    }
    int tail = max / 2 - 1, head = max - 1 - tail;
    for (int k = 0; k < head; k++)
        t_c(t, full.b[k]);
    t_c(t, '~');
    t_s(t, full.b + full.n - tail);
}

static void row_name(int i, int max, txt *t)
{
    path_name(g_ent[i].path, max, t);
}

/* ---- dialogs --------------------------------------------------------------------------------------------------------- */

/* A question (a confirm) that cannot open because another dialog is open waits and opens on a later UI pass (say_poll), instead of being dropped. One waits at most. A message
   (no question) goes to dk_ui_message, which waits in core/ui itself. */
#define SAY_PASSES 3000
static char g_say_title[48], g_say_text[48];
static dk_ui_confirm_fn *g_say_done;
static uint8_t g_say_pending;
static uint32_t g_say_wait;

static void say_poll(void);

/* What the last dialog said, for the device tests (DK_POPUP). */
static void say_record(const char *title, const char *text)
{
    copy_text(DK_POPUP, sizeof DK_POPUP, title);
    copy_text(DK_POPUP_TEXT, sizeof DK_POPUP_TEXT, text);
    DK_POPUPS++;
}

static void say_try(void)
{
    if (dk_ui_confirm(g_ui, g_say_title, g_say_text, g_say_done, 0) == 0) {
        say_record(g_say_title, g_say_text);
        g_say_pending = 0;
    }
}

static void say_poll(void)
{
    if (g_say_pending && ++g_say_wait < SAY_PASSES)
        say_try();
    if (!g_say_pending || g_say_wait >= SAY_PASSES) {
        g_say_pending = 0;
        dkrt_poll_remove((uintptr_t)say_poll);
    }
}

/* Says `title` and `text`: a message the user dismisses when `done` is 0, a question whose answer goes to `done` otherwise. */
static void say(const char *title, const char *text, dk_ui_confirm_fn *done)
{
    if (!done) {
        if (dk_ui_message(g_ui, title, text) == 0)
            say_record(title, text);
        return;
    }
    copy_text((uint8_t *)g_say_title, sizeof g_say_title, title);
    copy_text((uint8_t *)g_say_text, sizeof g_say_text, text);
    g_say_done = done;
    g_say_pending = 1;
    g_say_wait = 0;
    say_try();
    if (g_say_pending && dkrt_poll_add((uintptr_t)say_poll) != DKRT_OK)
        g_say_pending = 0;
}

static void fail_text(const char *what, int32_t code)
{
    txt t;
    t_init(&t);
    status_text(&t, code);
    say(what, t.b, 0);
}

/* ---- boot state ------------------------------------------------------------------------------------------------------ */

static void read_boot(void)
{
    dkrt_boot_info(&g_boot);
}

/* ---- the module store and the pending selection ---------------------------------------------------------------------- */

static int same_text(const uint8_t *a, const uint8_t *b, int max);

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
        if (dkrt_selection_path(k, p) != DKRT_OK)
            continue;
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

/* Is the file name `name` (a boot name: the leaf of a store path, 27 characters at most, NUL padded) the leaf of the path p? */
static int leaf_is(const uint8_t *p, const uint8_t *name)
{
    int start = 0;
    for (int k = 0; k < 63 && p[k]; k++)
        if (p[k] == '/')
            start = k + 1;
    for (int c = 0; c < BOOT_NAME_LEN - 1; c++) {
        if (p[start + c] != name[c])
            return 0;
        if (!name[c])
            return 1;
    }
    return 1;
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

static int same_text(const uint8_t *a, const uint8_t *b, int max)
{
    for (int i = 0; i < max; i++) {
        if (a[i] != b[i])
            return 0;
        if (!a[i])
            return 1;
    }
    return 1;
}

/* Scans the store: the runtime lists the .dkm files under modules/ with their header verdict, needs and loaded state. The pending selection starts again from the saved one. */
static void scan_store(void)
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
        dkm_selection_load(sel, 0, saved, loaded);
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
    dkm_selection_load(sel, NENT, saved, loaded);
    map_boot_names();
}

/* The runtime judges which of the entries fit next to the `ticked` ones. A refused plan (more pools than the ledger holds) leaves no verdict of an earlier call: every row is
   marked as not fitting, with the reason, and the line is empty. */
static void fit_into(const uint8_t *ticked)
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
static void refit(void)
{
    fit_into(dkm_selection_ticked(dkm_selection_get()));
}

static int wont(int i)
{
    return g_fit.rows[i].wont != 0;
}

/* ---- the DIGIKIT menu ------------------------------------------------------------------------------------------------ */

static void safe_notice(void *ctx, int32_t arg)
{
    (void)ctx;
    (void)arg;
    txt t;
    t_init(&t);
    safe_reason(&t, g_boot.reason);
    say("SAFE MODE", t.b, 0);
}

static void open_health(void *ctx, int32_t arg);
static void open_modules(void *ctx, int32_t arg);

static void fill_main(dk_ui_menu *m, void *ctx)
{
    (void)ctx;
    if (g_boot.safe != 0) {
        txt t;
        t_init(&t);
        t_s(&t, "SAFE: ");
        safe_reason(&t, g_boot.reason);
        dk_ui_menu_add_action(m, t.b, safe_notice, 0, 0);
    }
    dk_ui_menu_add_submenu(m, "ABOUT", g_about);
    dk_ui_menu_add_action(m, "HEALTH", open_health, 0, 0);
    dk_ui_menu_add_submenu(m, "MEMORY", g_mem);
    dk_ui_menu_add_action(m, "MODULES", open_modules, 0, 0);
}

/* ---- ABOUT ----------------------------------------------------------------------------------------------------------- */

/* Is the file that holds the boot name nm a build with --trace? */
static int traced_name(const uint8_t *nm)
{
    for (uint32_t i = 0; i < NENT; i++)
        if (leaf_is(g_ent[i].path, nm))
            return (g_ent[i].flags & DKRT_SCAN_TRACE) != 0;
    return 0;
}

static void arow(dk_ui_menu *m, const char *s)
{
    if (DK_ABOUT_N < 24)
        keep(DK_ABOUT[DK_ABOUT_N++], s);
    dk_ui_menu_add_text(m, s);
}

static void fill_about(dk_ui_menu *m, void *ctx)
{
    (void)ctx;
    DK_ABOUT_N = 0;
    /* the per-module TRACE tag reads the scan of the store: scan once when MODULES has not (a later scan of MODULES resets its ticks, so not again here) */
    if (STORE == 0)
        scan_store();
    arow(m, "DIGIKIT 0.1.0");
    DkrtStatus st;
    dkrt_status(&st);
    read_boot();
    txt t;
    t_init(&t);
    t_s(&t, "RUNTIME ");
    t_num(&t, st.runtime >> 16);
    t_c(&t, '.');
    t_num(&t, st.runtime >> 8 & 255);
    t_c(&t, '.');
    t_num(&t, st.runtime & 255);
    arow(m, t.b);
    DkrtDiag d;
    dkrt_diag(&d);
    /* a card the runtime does not write: why, and what that switches off */
    if (d.card_state == DKRT_CARD_FOREIGN || d.card_state == DKRT_CARD_UNREADABLE) {
        arow(m, "CARD READ-ONLY");
        t_init(&t);
        if (d.card_state == DKRT_CARD_FOREIGN) {
            t_s(&t, "NOT OURS AT ");
            t_num(&t, d.card_first_nonblank);
        } else {
            t_s(&t, "CARD UNREADABLE");
        }
        arow(m, t.b);
        arow(m, "NO BOOT COUNTER");
    }
    if (d.dsp_stopped != 0) {
        arow(m, "DSP STOPPED");
        if (d.dsp_crumb != 0) {
            /* the DSP's last breadcrumb: the step, the voice and the machine type (finding 48) */
            static const char *const step[8] = {"?",    "ENTER", "FOUND", "STOCK",
                                                "CALL", "RET",   "COPY",  "DONE"};
            uint32_t s = d.dsp_crumb & 0xff;
            t_init(&t);
            t_s(&t, "LAST: ");
            t_s(&t, s < 8 ? step[s] : "?");
            t_s(&t, " V");
            t_num(&t, (d.dsp_crumb >> 8) & 0xff);
            t_s(&t, " T");
            t_num(&t, d.dsp_crumb >> 16);
            arow(m, t.b);
        }
    }
    /* the last fault (a CPU crash or a DSP stop), kept on the card: FAULT: CPU CRASH or FAULT: DSP STOP, IN <module>, PC or the DSP site and step */
    for (uint32_t k = 0; k < d.fault_rows && k < DKRT_FAULT_ROWS; k++)
        arow(m, (const char *)d.fault_text[k]);
    if (g_boot.safe != 0) {
        t_init(&t);
        t_s(&t, "SAFE: ");
        safe_reason(&t, g_boot.reason);
        arow(m, t.b);
    }
    t_init(&t);
    t_s(&t, "BOOT: ");
    t_num(&t, g_boot.loaded);
    t_s(&t, " OF ");
    t_num(&t, g_boot.count);
    t_s(&t, " OK");
    arow(m, t.b);
    /* each boot index with the name the runtime holds it under (dkrt_boot_name) and its result: a live load keeps the index of its file or takes a free
       one, so a module loaded since the boot is listed and a name never meets another module's state */
    if (dkrt_selection_count() < 0)
        arow(m, "SELECTION READ ERROR");
    uint32_t n = g_boot.count > DKRT_BOOT_ROWS ? DKRT_BOOT_ROWS : g_boot.count;
    for (uint32_t k = 0; k < n; k++) {
        uint8_t nm[BOOT_NAME_LEN];
        if (dkrt_boot_name(k, nm) != DKRT_OK || !nm[0])
            continue;
        t_init(&t);
        name_of(nm, path_len(nm, BOOT_NAME_LEN - 1), 17, 0, &t);
        arow(m, t.b);
        t_init(&t);
        result_text(&t, g_boot.states[k], g_boot.results[k], g_boot.needs[k], g_boot.detail[k]);
        if (traced_name(nm))
            t_s(&t, " TRACE");
        arow(m, t.b);
    }
    t_init(&t);
    t_s(&t, "FREE ");
    t_num(&t, st.arena_free / 1024);
    t_s(&t, " KB");
    arow(m, t.b);
    arow(m, d.ram_kept != 0 ? "RAM KEPT: YES" : "RAM KEPT: NO");
}

/* ---- MEMORY ---------------------------------------------------------------------------------------------------------- */

/* One row for every pool the runtime reports that has a menu label and a limit (a pool with no limit, the firmware heap of a device with static memory, has no row): the label
   (4 characters), an 8-character bar (| used, . free: both are 2 pixels wide, so the bar keeps its width; # is 6 pixels and a full bar runs off the row), the figure.
   The figure is a percent for bytes and DSP load, used/limit for counts. CPU is the module arena alone: the system package has its own block and is not in it, so
   the row reads 0% with no modules. RAM is the firmware heap, reported only on a device whose runtime memory comes from it. The health page reads no heap figures: this row is
   their one place. The pools without a label (the staging buffer, the selection, the store) have no row. */
static int pool_is(const DkrtPool *e, uint32_t name)
{
    return e->owner == DKRT_OWNER_CORE && e->name == name;
}

/* One text row of the page, kept in DK_MEM for the tests. */
static void mem_add(dk_ui_menu *m, const txt *t)
{
    if (DK_MEM_N < MEM_ROWS)
        keep(DK_MEM[DK_MEM_N++], t->b);
    dk_ui_menu_add_text(m, t->b);
}

/* A row in the page's own style with no bar: the label (4 characters), eight dots where the bar would be, and the figure. */
static void mem_plain(txt *t, const char *label)
{
    t_init(t);
    t_s(t, label);
    t_c(t, ' ');
    t_s(t, "........ ");
}

/* A pool whose limit is a table of the runtime itself (limit kind INTERNAL: the module records) has no bar and no limit on the page: memory bounds it, not the table. It has
   two rows, `MODS ........ 12` (the count) and `FREE ........ 412 K` (what is left of the arena; the CPU row has the arena's own bar). */
static void mem_internal(dk_ui_menu *m, const DkrtPool *e, uint32_t arena_free)
{
    txt t;
    char label[5] = {0};
    for (uint32_t k = 0; k < 4; k++)
        label[k] = e->label[k] ? (char)e->label[k] : ' ';
    mem_plain(&t, label);
    t_num(&t, e->used);
    mem_add(m, &t);
    mem_plain(&t, "FREE");
    t_num(&t, arena_free / 1024);
    t_s(&t, " K");
    mem_add(m, &t);
}

static void mem_row(dk_ui_menu *m, const DkrtPool *e, uint32_t arena_free)
{
    if (e->limit_kind == DKRT_LIMIT_INTERNAL) {
        mem_internal(m, e, arena_free);
        return;
    }
    uint32_t used = e->used > e->limit ? e->limit : e->used;
    uint32_t full = used * 8 / e->limit;
    int pct = pool_is(e, DKRT_POOL_ARENA) || pool_is(e, DKRT_POOL_DSP_AREA) ||
              pool_is(e, DKRT_POOL_HEAP) || pool_is(e, DKRT_POOL_DSP_COST);
    txt t;
    t_init(&t);
    for (uint32_t k = 0; k < 4; k++)
        t_c(&t, e->label[k] ? (char)e->label[k] : ' ');
    t_c(&t, ' ');
    for (uint32_t k = 0; k < 8; k++)
        t_c(&t, k < full ? '|' : '.');
    t_c(&t, ' ');
    if (pct) {
        t_num(&t, used * 100 / e->limit);
        t_c(&t, '%');
    } else {
        t_num(&t, e->used);
        t_c(&t, '/');
        t_num(&t, e->limit);
    }
    mem_add(m, &t);
}

static void fill_mem(dk_ui_menu *m, void *ctx)
{
    (void)ctx;
    DK_MEM_N = 0;
    DkrtPool pools[POOL_PAGE];
    DkrtStatus st;
    dkrt_status(&st);
    dkrt_heap_refresh(); /* a current heap sample for the RAM row (at most twice a second) */
    uint32_t at = 0;
    for (;;) {
        uint32_t n = dkrt_capacity(pools, at, POOL_PAGE);
        if (n == 0)
            break;
        for (uint32_t k = 0; k < n; k++)
            if (pools[k].label[0] != 0 && pools[k].limit != 0)
                mem_row(m, &pools[k], st.arena_free);
        at += n;
    }
}

/* ---- HEALTH (finding 41) --------------------------------------------------------------------------------------------- */

/* The page refreshes when this many DSP blocks passed (half a second), or every 60 UI passes without the block clock. */
#define H_BLOCKS 750

/* n bytes as 12.3 MB (tenths) or, below a megabyte, 511 KB. */
static void size_text(txt *t, uint32_t n)
{
    if (n >= 1024 * 1024) {
        uint32_t tenth = (n / 1024 * 10) / 1024;
        t_num(t, tenth / 10);
        t_c(t, '.');
        t_num(t, tenth % 10);
        t_s(t, " MB");
    } else {
        t_num(t, n / 1024);
        t_s(t, " KB");
    }
}

/* A size in KiB as 812 KB, 12.3 MB or 21.9 GB (the store figures: a store can be 22 GiB). */
static void size_text_kb(txt *t, uint32_t kb)
{
    if (kb >= 1024 * 1024) {
        uint32_t tenth = (kb / 1024 * 10) / 1024;
        t_num(t, tenth / 10);
        t_c(t, '.');
        t_num(t, tenth % 10);
        t_s(t, " GB");
    } else if (kb >= 1024) {
        uint32_t tenth = (kb * 10) / 1024;
        t_num(t, tenth / 10);
        t_c(t, '.');
        t_num(t, tenth % 10);
        t_s(t, " MB");
    } else {
        t_num(t, kb);
        t_s(t, " KB");
    }
}

/* A load in tenths of a percent as 37%. */
static void pct_text(txt *t, uint32_t x10)
{
    t_num(t, (x10 + 5) / 10);
    t_c(t, '%');
}

/* The next free row of the proof array DK_LINES; the page has up to 12 rows (the two BIG rows, the largest free block, only show when it differs from the total; the page is about 16 characters wide). */
static int g_hrows;

static void hrow(dk_ui_menu *m, const txt *t)
{
    if (g_hrows < 12)
        keep(DK_LINES[g_hrows++], t->b);
    dk_ui_menu_add_text(m, t->b);
}

static void fill_health(dk_ui_menu *m, void *ctx)
{
    (void)ctx;
    const DkrtHealth *h = &DK_HEALTH;
    txt t;
    for (int r = 0; r < 12; r++)
        keep(DK_LINES[r], "");
    g_hrows = 0;
    t_init(&t);
    /* relative to the quietest window since boot, not to the CPU's capacity */
    t_s(&t, "CPU REL ");
    if (h->flags & DKRT_HEALTH_CPU)
        pct_text(&t, h->cpu_x10);
    else
        t_s(&t, "--");
    hrow(m, &t);
    /* the DSP rows: only on a device with a DSP (DKRT_HEALTH_NO_DSP is the device file's capability) */
    if (!(h->flags & DKRT_HEALTH_NO_DSP)) {
        t_init(&t);
        /* the DSP block handler's share of one audio block, taking a 1 GHz DSP clock (finding 100) */
        t_s(&t, "DSP LOAD ");
        if (h->flags & DKRT_HEALTH_DSP)
            pct_text(&t, h->dsp_avg_x10);
        else
            t_s(&t, "--");
        hrow(m, &t);
        t_init(&t);
        t_s(&t, "DSP MAX ");
        if (h->flags & DKRT_HEALTH_DSP)
            pct_text(&t, h->dsp_max_x10);
        else
            t_s(&t, "--");
        hrow(m, &t);
    }
    /* the firmware heap's figures are the MEMORY page's RAM row (one source); here only what is wrong with it or with the runtime's memory:
       BAD (the heap's free lists look corrupt), DMG (a guard of the runtime's blocks broke: no module job runs until a restart) and CUT (the
       heap walk stopped at its bound, so the RAM row's free figure is a lower bound) */
    if (h->flags & (DKRT_HEALTH_HEAP_BAD | DKRT_HEALTH_MEMORY_DAMAGED | DKRT_HEALTH_HEAP_CUT)) {
        t_init(&t);
        t_s(&t, "MEM");
        if (h->flags & DKRT_HEALTH_HEAP_BAD)
            t_s(&t, " BAD");
        if (h->flags & DKRT_HEALTH_MEMORY_DAMAGED)
            t_s(&t, " DMG");
        if (h->flags & DKRT_HEALTH_HEAP_CUT)
            t_s(&t, " CUT");
        hrow(m, &t);
    }
    t_init(&t);
    t_s(&t, "CPU FREE ");
    size_text(&t, h->arena_free);
    hrow(m, &t);
    /* arena_largest is a payload (block size minus the 16-byte block header, DK_ARENA_HDR); arena_free sums block sizes */
    if (h->arena_largest + DK_ARENA_HDR < h->arena_free) {
        t_init(&t);
        t_s(&t, "CPU BIG ");
        size_text(&t, h->arena_largest);
        hrow(m, &t);
    }
    if (!(h->flags & DKRT_HEALTH_NO_DSP)) {
        t_init(&t);
        t_s(&t, "DSP FREE ");
        if (h->dsp_area_total != 0)
            size_text(&t, h->dsp_area_free);
        else
            t_s(&t, "--");
        hrow(m, &t);
        if (h->dsp_area_total != 0 && h->dsp_area_largest < h->dsp_area_free) {
            t_init(&t);
            t_s(&t, "DSP BIG ");
            size_text(&t, h->dsp_area_largest);
            hrow(m, &t);
        }
    }
    /* the card: the capacity the firmware's driver reports, in GB of 10^9 bytes with one decimal (sectors * 512 / 10^8 tenths, within 0.001 %) */
    t_init(&t);
    t_s(&t, "CARD ");
    if (h->card_sectors == 0xffffffffu || h->card_sectors == 0) {
        t_s(&t, "--");
    } else {
        uint32_t tenths = h->card_sectors / 195312u;
        t_num(&t, tenths / 10);
        t_c(&t, '.');
        t_num(&t, tenths % 10);
        t_s(&t, " GB");
    }
    hrow(m, &t);
    t_init(&t);
    t_s(&t, "STORE USED ");
    if (h->flags & DKRT_HEALTH_STORE)
        size_text_kb(&t, h->store_used);
    else
        t_s(&t, "--");
    hrow(m, &t);
    t_init(&t);
    t_s(&t, "STORE FREE ");
    if (h->flags & DKRT_HEALTH_STORE)
        size_text_kb(&t, h->store_free);
    else
        t_s(&t, "--");
    hrow(m, &t);
    if (!(h->flags & DKRT_HEALTH_MODULE)) {
        t_init(&t);
        t_s(&t, "NO HEALTH MODULE");
        hrow(m, &t);
    }
}

static void refresh_health(void)
{
    dkrt_health(&DK_HEALTH);
    dk_ui_menu_refresh(DK_HEALTH_MENU);
    DK_REDRAWS++;
}

/* The UI loop's per-pass call while the HEALTH page is registered: refresh about twice a second without a key press, and stop when
   the page was closed. */
void dk_poll(void)
{
    DK_POLLS++;
    if (!DK_HEALTH_MENU) {
        dkrt_poll_remove((uintptr_t)dk_poll);
        return;
    }
    if (dk_ui_menu_is_open(DK_HEALTH_MENU)) {
        g_seen = 1;
    } else if (g_seen) {
        dkrt_poll_remove((uintptr_t)dk_poll);
        g_seen = 0;
        return;
    } else {
        return;
    }
    uint32_t b = dkrt_blocks();
    if (b != 0) {
        if (g_last != 0 && b - g_last < H_BLOCKS)
            return;
        g_last = b;
    } else {
        if (++g_calls < 60)
            return;
        g_calls = 0;
    }
    refresh_health();
}

static void open_health(void *ctx, int32_t arg)
{
    (void)ctx;
    (void)arg;
    dkrt_health(&DK_HEALTH);
    DK_REDRAWS++;
    dk_ui_menu_open(DK_HEALTH_MENU);
    g_seen = 0;
    g_last = 0;
    g_calls = 0;
    dkrt_poll_add((uintptr_t)dk_poll);
}

/* ---- MODULES --------------------------------------------------------------------------------------------------------- */

/* A size in bytes as <1K, 259K or 1.2M. */
static void bytes_text(txt *t, uint32_t n)
{
    if (n >= 1024 * 1024) {
        uint32_t tenth = (n / 1024 * 10) / 1024;
        t_num(t, tenth / 10);
        t_c(t, '.');
        t_num(t, tenth % 10);
        t_c(t, 'M');
    } else if (n < 1024) {
        t_s(t, "<1K");
    } else {
        t_num(t, n / 1024);
        t_c(t, 'K');
    }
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
static void set_tick(int row)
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

/* The loaded module of a store row that has a menu function: its dkrt_module index, or -1. */
static int settings_module(int row, DkrtModule *mod)
{
    if (row < 0 || row >= (int)NENT)
        return -1;
    for (uint32_t k = 0; k < MAX_SET && dkrt_module(k, mod) == DKRT_OK; k++)
        if (same_text(g_ent[row].path, mod->path, 63))
            return mod->menu && mod->state == DKRT_MOD_LOADED ? (int)k : -1;
    return -1;
}

/* The fill of a module's settings menu: the module adds the rows. ctx is the cache slot; the module is found by the path the slot holds. */
static void fill_settings(dk_ui_menu *m, void *ctx)
{
    static DkrtModule mod;
    uint32_t slot = (uint32_t)(uintptr_t)ctx;
    /* The rows a module adds hold pointers into its code (callbacks) and data. They exist only while the page is open: g_set_open is set at the open and cleared
       when the page is left (settings_release), and a fill after that, or one for a module that is gone, adds a text row only. So the page keeps no pointer into a
       module that can be unloaded. */
    if (g_set_open[slot])
        for (uint32_t k = 0; dkrt_module(k, &mod) == DKRT_OK; k++)
            if (same_text(mod.path, g_set_path[slot], 63)) {
                if (mod.menu) {
                    DK_CALL_MENU(mod.menu, mod.ctx, m);
                    return;
                }
                break;
            }
    dk_ui_menu_add_text(m, g_set_open[slot] ? "MODULE NOT LOADED" : "CLOSED");
}

/* The page of a slot that was left: fill it again without the module, which drops the module's rows. All of them at once. */
static void settings_release(void)
{
    for (int k = 0; k < MAX_SET; k++)
        if (g_set_open[k] && (!g_set[k] || !dk_ui_menu_is_open(g_set[k]))) {
            g_set_open[k] = 0;
            if (g_set[k])
                dk_ui_menu_refresh(
                    g_set
                        [k]); /* the rows of the module are gone before the module can be unloaded */
            if (g_set_hold[k]) {
                dkrt_menu_release(g_set_hold[k], 0);
                g_set_hold[k] = 0;
            }
        }
}

/* The UI loop's per-pass call while a settings page is open: release the pages the user left. */
static void settings_poll(void)
{
    settings_release();
    for (int k = 0; k < MAX_SET; k++)
        if (g_set_open[k])
            return;
    dkrt_poll_remove((uintptr_t)settings_poll);
}

/* The cache slot of the module at store path p: the slot that holds it, else a free one (taken for it), else -1. */
static int settings_slot(const uint8_t *p)
{
    for (int s = 0; s < MAX_SET; s++)
        if (g_set_path[s][0] && same_text(g_set_path[s], p, 63))
            return s;
    for (int s = 0; s < MAX_SET; s++)
        if (!g_set_path[s][0]) {
            for (int c = 0; c < 63 && p[c]; c++)
                g_set_path[s][c] = p[c];
            return s;
        }
    return -1;
}

static void open_settings(int row)
{
    if (dkm_apply_running(dkm_apply_get()))
        return;
    static DkrtModule mod;
    if (settings_module(row, &mod) < 0)
        return;
    int k = settings_slot(mod.path);
    if (k < 0)
        return;
    if (!g_set[k]) {
        /* the title is the module's name without its author (digikit/remote: REMOTE); the wide title bar holds 28 characters; the stock bar cuts a longer one at the start with '..' */
        int from = 0;
        for (int c = 0; c < 32 && mod.name[c]; c++)
            if (mod.name[c] == '/')
                from = c + 1;
        copy_text((uint8_t *)g_set_title[k], NAME_ROW, "");
        for (int c = 0; c < NAME_ROW - 1 && mod.name[from + c]; c++)
            g_set_title[k][c] = upper((char)mod.name[from + c]);
        g_set_desc[k].name = "DigikitModuleMenu";
        g_set_desc[k].title = g_set_title[k];
        g_set_desc[k].flags = DK_UI_WIDE;
        g_set_desc[k].fill = fill_settings;
        g_set_desc[k].arg = (void *)(uintptr_t)k;
        g_set[k] = dk_ui_menu_new(g_ui, &g_set_desc[k]);
        if (!g_set[k])
            g_set_path[k][0] = 0; /* the slot is free again */
    }
    if (g_set[k]) {
        if (!g_set_hold[k]) {
            g_set_hold[k] =
                (uintptr_t)mod
                    .menu; /* before the module adds its rows: the module stays loaded while the page is open */
            dkrt_menu_built(g_set_hold[k], 0);
        }
        g_set_open[k] = 1;
        dkrt_poll_add((uintptr_t)settings_poll);
        dk_ui_menu_open(g_set[k]);
    }
}

/* What the selection says of module i. */
static uint32_t entry_state(int i, dkm_entry *e)
{
    const uint8_t *path = g_ent[i].path;
    return dkm_selection_entry(dkm_selection_get(), dkm_apply_get(), (uint32_t)i,
                               (const char *)path, (uint32_t)path_len(path, 63), e);
}

/* The missing module of one this boot did not load (usb-bulk): its load failed with E_IMPORT and the runtime kept the name; 0 when not. */
static const uint8_t *row_needs(int i)
{
    dkm_entry e;
    entry_state(i, &e);
    int k = g_sel_of[i];
    if (e.mismatch != 1 || k < 0 || (uint32_t)k >= DKRT_BOOT_ROWS || (uint32_t)k >= g_boot.count)
        return 0;
    return g_boot.results[k] == DKRT_E_IMPORT && g_boot.needs[k][0] ? g_boot.needs[k] : 0;
}

/* The facts of module i for its INFO page. The fit rule runs twice (the module alone, then next to the checked ones) and is run again
   for the checked set at the end, so the next fill of the list shows its verdicts. */
typedef struct info_facts {
    char author[DKRT_SCAN_AUTHOR + 1];
    txt size, dsp, cpu, needs, reason; /* empty: the menu does not have the fact */
    uint32_t version;
    uint8_t has_version;
    uint8_t fit; /* the `fit` of dkm_info: 0 fits, 1 does not (reason), 2 not compatible */
} info_facts;

static void info_gather(int i, info_facts *f)
{
    const DkrtScan *e = &g_ent[i];
    DkrtModuleHeader hdr;
    static uint8_t only[MAX_ENT];
    f->has_version = dkrt_module_header(e->first, &hdr) == DKRT_OK;
    f->version = f->has_version ? hdr.version : 0;
    for (uint32_t k = 0; k < DKRT_SCAN_AUTHOR; k++)
        f->author[k] = (char)e->author[k];
    f->author[DKRT_SCAN_AUTHOR] = 0;
    for (char *c = f->author; *c; c++)
        *c = upper(*c);
    t_init(&f->size);
    if (e->flags & DKRT_SCAN_NEEDS)
        t_b(&f->size, g_fit.rows[i].mem, DKRT_FIT_MEM);
    else
        bytes_text(&f->size, e->size);
    /* the module alone: its share of the DSP and the CPU memory, as the fit rule's line `DSP 52% CPU 1%` says */
    for (uint32_t k = 0; k < MAX_ENT; k++)
        only[k] = (int)k == i;
    fit_into(only);
    t_init(&f->dsp);
    t_init(&f->cpu);
    {
        const uint8_t *line = g_fit.line;
        int cut = 0;
        while (line[cut] && !(line[cut] == ' ' && line[cut + 1] == 'C' && line[cut + 2] == 'P'))
            cut++;
        if (line[0]) {
            t_b(&f->dsp, line + 4, cut > 4 ? cut - 4 : 0);                   /* after `DSP ` */
            t_b(&f->cpu, line + (line[cut] ? cut + 5 : cut), DKRT_FIT_LINE); /* after ` CPU ` */
        }
    }
    /* does it fit next to the checked ones */
    const uint8_t *ticked = dkm_selection_ticked(dkm_selection_get());
    for (uint32_t k = 0; k < MAX_ENT; k++)
        only[k] = ticked[k] || (int)k == i;
    fit_into(only);
    t_init(&f->reason);
    if (NOK[i]) {
        f->fit = 2;
    } else if (wont(i)) {
        f->fit = 1;
        t_b(&f->reason, g_fit.rows[i].reason, DKRT_FIT_REASON);
    } else {
        f->fit = 0;
    }
    t_init(&f->needs);
    if (row_needs(i))
        t_needs(&f->needs, row_needs(i));
    refit();
}

/* ---- the browser view (browser_view.h) and the apply ----------------------------------------------------------------- */

static void live_poll(void);

static uint32_t browser_count(void *ctx)
{
    (void)ctx;
    return STORE == 1 ? NENT : 0; /* a store error is all the list says, as an empty text */
}

/* Row i of the browser view: the module's identity (its store path), its label (the file name without the folder and the .dkm), and what the menu knows of it. The texts point into g_ent, which a
   scan changes; the view reads the rows again after each. */
static void browser_entry(void *ctx, uint32_t i, dkm_entry *out, uint8_t *checked)
{
    (void)ctx;
    const uint8_t *path = g_ent[i].path;
    int len = stem_len(path), start = 0;
    for (int k = 0; k < len; k++)
        if (path[k] == '/')
            start = k + 1;
    out->id = (const char *)path;
    out->id_len = (uint32_t)path_len(path, 63);
    out->name = (const char *)path + start;
    out->name_len = (uint32_t)(len - start);
    out->category = g_ent[i].category;
    out->unmet = (g_ent[i].flags & DKRT_SCAN_NEEDS) && (g_ent[i].flags & DKRT_SCAN_NEED_UNMET);
    out->too_big = NOK[i] || wont((int)i);
    DkrtModule mod;
    out->settings = settings_module((int)i, &mod) >= 0;
    *checked = (uint8_t)entry_state((int)i, out);
}

/* YES on a row of the view. */
static void browser_toggle(void *ctx, uint32_t i)
{
    (void)ctx;
    set_tick((int)i);
}

/* INFO on a row of the view: the facts for its page. The texts live in the static `f` until the next call; the model copies them. */
static void browser_info(void *ctx, uint32_t i, dkm_info *out)
{
    static info_facts f;
    (void)ctx;
    info_gather((int)i, &f);
    out->author = f.author;
    out->size = f.size.b;
    out->dsp = f.dsp.b;
    out->cpu = f.cpu.b;
    out->needs = f.needs.b;
    out->reason = f.reason.b;
    out->version = f.version;
    out->has_version = f.has_version;
    out->fit = f.fit;
}

static void browser_settings(void *ctx, uint32_t i)
{
    (void)ctx;
    open_settings((int)i);
}

static int browser_locked(void *ctx)
{
    (void)ctx;
    return (int)dkm_apply_running(dkm_apply_get());
}

/* What a list with no row says: the store's error, or that the card has no module. */
static const char *browser_empty(void *ctx)
{
    (void)ctx;
    return browser_store_text(STORE, NENT);
}

static int browser_safe(void *ctx)
{
    (void)ctx;
    return g_boot.safe != 0;
}

/* ---- leaving MODULES: APPLY n CHANGES? ------------------------------------------------------------------------------- */

/* After the "<NAME> NOT APPLIED" dialog: the saved selection loads at a restart, so offer it. */
static void restart_answer(void *ctx, int32_t yes)
{
    (void)ctx;
    if (!yes)
        return;
    int32_t r = dkrt_restart();
    browser_view_refresh(); /* the saved selection against what is loaded */
    fail_text("NO RESTART", r);
}

static void not_applied_done(void *ctx, int32_t yes)
{
    (void)ctx;
    (void)yes;
    say("RESTART TO APPLY?", "THE CHANGE IS SAVED", restart_answer);
}

/* Scans again after a job: the runtime's counters and which modules are loaded; the view shows it. */
static void live_rescan(void)
{
    read_boot();
    scan_store();
    refit();
    browser_view_refresh();
}

/* The run ended without a job's success: the dialog with the status text, then the restart question (the selection is saved). */
static void live_stop(const uint8_t *path, int32_t code)
{
    dkrt_poll_remove((uintptr_t)live_poll);
    live_rescan();
    txt title, why;
    t_init(&title);
    if (path) {
        path_name(path, 10, &title);
        t_s(&title, " NOT APPLIED");
    } else {
        t_s(&title, "NOT APPLIED");
    }
    t_init(&why);
    status_text(&why, code);
    say(title.b, why.b, not_applied_done);
}

static int32_t job_start(void *ctx, uint32_t op, const uint8_t *path)
{
    (void)ctx;
    return dkrt_live(op, path);
}

static int32_t job_finished(void *ctx, int32_t *result)
{
    (void)ctx;
    DkrtLive st;
    dkrt_live_state(&st);
    if (st.phase != 2)
        return 0;
    *result = st.result;
    return 1;
}

/* What a pass of the run asks of the menu, by dkm_apply_poll's step. */
static void step_idle(int32_t code)
{
    (void)code;
    dkrt_poll_remove((uintptr_t)live_poll);
}

static void step_changed(int32_t code)
{
    (void)code;
    browser_view_refresh(); /* the module reads WAITING, LOADING or UNLOADING */
}

static void step_next(int32_t code)
{
    (void)code;
    live_rescan();
}

static void step_done(int32_t code)
{
    (void)code;
    dkrt_poll_remove((uintptr_t)live_poll);
    live_rescan();
    browser_view_close();
}

static void step_failed(int32_t code)
{
    live_stop(dkm_apply_path(dkm_apply_get()), code);
}

/* A table, not a chain of compares: the compiler turns those into a jump table in the code, which the ColdFire image check refuses. */
static void (*const on_step[DKM_STEP_FAILED + 1])(int32_t) = {[DKM_STEP_IDLE] = step_idle,
                                                              [DKM_STEP_CHANGED] = step_changed,
                                                              [DKM_STEP_NEXT] = step_next,
                                                              [DKM_STEP_DONE] = step_done,
                                                              [DKM_STEP_FAILED] = step_failed};

/* The UI loop's per-pass call while a run is on: one job at a time (the runtime has one). It does not need the view: the run and its last dialog go on when a page key closed it. */
static void live_poll(void)
{
    const dkm_jobs jobs = {job_start, job_finished, 0};
    int32_t code;
    uint32_t step = dkm_apply_poll(dkm_apply_get(), &jobs, &code);
    if (step <= DKM_STEP_FAILED && on_step[step])
        on_step[step](code);
}

static const uint8_t *path_of(void *ctx, uint32_t i)
{
    (void)ctx;
    return g_ent[i].path;
}

/* Writes the ticked modules as the saved selection: the paged API, so the draft holds every ticked row, however many (the runtime's memory bounds it, not the head record's eight paths). */
static int32_t write_selection(void)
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

/* Saves the selection. Leaving safe mode restarts (dkrt_restart returns only when it refuses); every other change runs live: the unloads, then the loads, polled from the UI loop. */
static void apply(void)
{
    if (g_selection_error != DKRT_OK) {
        fail_text("NOT SAVED", g_selection_error);
        return;
    }
    int32_t r = write_selection();
    if (r != DKRT_OK) {
        fail_text("NOT SAVED", r);
        return;
    }
    dkm_selection *sel = dkm_selection_get();
    dkm_apply *run = dkm_apply_get();
    uint32_t plan = dkm_apply_plan(run, sel, g_boot.safe != 0, path_of, 0);
    dkm_selection_saved(sel);
    if (plan == DKM_PLAN_RESTART) {
        r = dkrt_restart();
        browser_view_refresh(); /* a refused restart: the view shows what the saved selection still has to change */
        fail_text("NO RESTART", r);
        return;
    }
    if (plan == DKM_PLAN_NOTHING) { /* nothing to load or unload: the selection is saved */
        browser_view_close();
        return;
    }
    settings_release(); /* no page keeps rows of a module the run may unload */
    r = dkrt_poll_add((uintptr_t)live_poll);
    if (r !=
        DKRT_OK) { /* the run cannot be polled: the selection is saved, so a restart applies it */
        dkm_apply_stop(run);
        live_stop(0, r);
        return;
    }
    browser_view_refresh();
}

static void apply_answer(void *ctx, int32_t yes)
{
    (void)ctx;
    if (yes) {
        apply();
    } else { /* drops the pending changes and leaves the list */
        dkm_selection_discard(dkm_selection_get());
        browser_view_close();
    }
}

/* NO at the list: 0 to close the view, 1 while a question is asked. */
static int browser_back(void *ctx)
{
    (void)ctx;
    uint32_t n;
    uint32_t leave = dkm_selection_leave(dkm_selection_get(), g_boot.safe != 0, &n);
    if (leave == DKM_LEAVE_CLOSE)
        return 0;
    txt t;
    t_init(&t);
    if (leave == DKM_LEAVE_ASK) {
        t_s(&t, "APPLY ");
        t_num(&t, n);
        t_s(&t, n == 1 ? " CHANGE?" : " CHANGES?");
        say(t.b, "NO RESTART", apply_answer);
        return 1;
    }
    if (n) {
        t_num(&t, n);
        t_s(&t, n == 1 ? " CHANGE" : " CHANGES");
    } else {
        t_s(&t, "LEAVES SAFE MODE");
    }
    say("APPLY & RESTART?", t.b, apply_answer);
    return 1;
}

static void open_modules(void *ctx, int32_t arg)
{
    (void)ctx;
    (void)arg;
    read_boot();
    scan_store();
    refit();
    const browser_source src = {browser_count,
                                browser_entry,
                                browser_toggle,
                                browser_info,
                                browser_settings,
                                browser_back,
                                browser_locked,
                                browser_empty,
                                browser_safe,
                                0,
                                0};
    int opened = browser_view_open(g_ui, &src);
    if (opened == BROWSER_TOO_MANY)
        say("MODULES", "TOO MANY MODULES", 0);
    else if (opened != BROWSER_OPENED)
        say("MODULES", "NOT ENOUGH MEMORY", 0);
}

/* ---- the SETTINGS row ------------------------------------------------------------------------------------------------ */

static const dk_ui_menu_desc main_desc = {
    .name = "DigikitMenu", .title = "DIGIKIT", .fill = fill_main};
static const dk_ui_menu_desc about_desc = {
    .name = "DigikitAboutMenu", .title = "ABOUT", .flags = DK_UI_TEXT_PAGE, .fill = fill_about};
static const dk_ui_menu_desc health_desc = {
    .name = "DigikitHealthMenu", .title = "HEALTH", .flags = DK_UI_TEXT_PAGE, .fill = fill_health};
static const dk_ui_menu_desc mem_desc = {
    .name = "DigikitMemoryMenu", .title = "MEMORY", .flags = DK_UI_TEXT_PAGE, .fill = fill_mem};
static void open_main(void *ctx, int32_t arg)
{
    (void)ctx;
    (void)arg;
    read_boot();
    if (!g_main) {
        g_ui = dk_ui_core_handle();
        g_about = dk_ui_menu_new(g_ui, &about_desc);
        DK_HEALTH_MENU = dk_ui_menu_new(g_ui, &health_desc);
        g_mem = dk_ui_menu_new(g_ui, &mem_desc);
        g_main = dk_ui_menu_new(g_ui, &main_desc);
    }
    if (!g_main)
        return;
    dk_ui_menu_open(g_main);
    if (g_boot.safe != 0 && !g_safe_shown) {
        g_safe_shown = 1;
        safe_notice(0, 0);
    }
}

/* Called by core/ui from its hook at the end of the SETTINGS rebuild, with the settings menu: adds DIGIKIT after SYSTEM. */
void dk_app_settings_rows(uint8_t *settings_menu)
{
    dk_ui_stock_row(settings_menu, "DIGIKIT", open_main, 0);
}

/* For the test that calls the module in place: the number of .dkm entries found by the last scan. */
uint32_t dk_entry_count(void)
{
    return NENT;
}
/* x */
