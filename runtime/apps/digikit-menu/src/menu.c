/* core/digikit-menu: SETTINGS > DIGIKIT, written in C on <dk/platform/ui.h> (core/ui draws it with the firmware's own views).
 *
 * DIGIKIT is a view (pages_view.h): the logo and the rows ABOUT, HEALTH, MEMORY, MODULES and SHORTCUTS (a page over the shortcuts service, shortcuts_view.h), in safe mode with the reason above them. ABOUT, HEALTH and MEMORY are views of their own; MODULES is the browser view (browser_view.h): one row per .dkm file of the store. The check mark of a row means "loaded"; it
 * starts from the saved selection. RIGHT opens the side panel (LOAD or UNLOAD, SETTINGS... for a loaded module that has a menu function, INFO). The check mark is the only on/off of a module.
 * Nothing is saved until NO leaves the list with changes pending and APPLY n CHANGES? is answered with YES. The change then runs live: the selection is saved, the unloads are queued and then the
 * loads (dkrt_live, one job at a time; the module of the running job reads LOADING or UNLOADING), and the store is scanned again after each job. A job the runtime refuses or that fails ends the
 * run with "<NAME> NOT APPLIED" and RESTART TO APPLY?. A restart is direct only to leave safe mode (APPLY & RESTART?).
 *
 * The rules of the pending selection and of a run are Rust (dkm_apply.h); the runtime does the work: dkrt_scan (the files, their needs), dkrt_fit (what fits next to the checked ones) and the
 * selection, live and restart calls. One file per concept: store.h (the scan, the boot state, the fit), apply_flow.h, info_facts.h, module_settings.h, page_facts.h, say.h, module_names.h,
 * result_words.h and text_builder.h. This file holds the entry points: the SETTINGS row, the DIGIKIT root and MODULES.
 *
 * The globals without static (store.h, say.c, page_facts.c) are read by a host through the host directory (the `MENU_*` ids of runtime/core/abi.toml).
 * The module links without memcpy and memset: no struct copies, no aggregate initialisers of large objects. */
#include <stdint.h>
#include <stddef.h>
#include <dk/platform/ui.h>
#include <dk_ui_core.h>
#include "dkrt.h"
#include "apply_flow.h"
#include "browser_view.h"
#include "dkm_apply.h"
#include "info_facts.h"
#include "menu.h"
#include "module_names.h"
#include "module_settings.h"
#include "page_facts.h"
#include "pages_view.h"
#include "say.h"
#include "shortcuts_view.h"
#include "store.h"
#include "text_builder.h"

static uint32_t g_safe_shown;
static dk_ui *g_ui; /* core/ui's handle (dk_ui_core_handle), set at the first open */

dk_ui *menu_ui(void)
{
    return g_ui;
}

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
    const uint8_t *path = store_row(i)->path;
    int len = stem_len(path), start = 0;
    for (int k = 0; k < len; k++)
        if (path[k] == '/')
            start = k + 1;
    out->id = (const char *)path;
    out->id_len = (uint32_t)path_len(path, 63);
    out->name = (const char *)path + start;
    out->name_len = (uint32_t)(len - start);
    out->category = store_row(i)->category;
    out->unmet =
        (store_row(i)->flags & DKRT_SCAN_NEEDS) && (store_row(i)->flags & DKRT_SCAN_NEED_UNMET);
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
    out->traced = f.traced;
    out->result = f.result.b;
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
    return store_boot()->safe != 0;
}

static void open_modules(void)
{
    read_boot();
    scan_store();
    refit();
    if (store_cut()) { /* a cut list is never shown */
        say("MODULES", "TOO MANY MODULES", 0);
        return;
    }
    const browser_source src = {browser_count,
                                browser_entry,
                                browser_toggle,
                                browser_info,
                                browser_settings,
                                browser_back,
                                browser_locked,
                                browser_empty,
                                browser_safe,
                                browser_closed,
                                0};
    int opened = browser_view_open(g_ui, &src);
    if (opened == BROWSER_TOO_MANY)
        say("MODULES", "TOO MANY MODULES", 0);
    else if (opened != BROWSER_OPENED)
        say("MODULES", "NOT ENOUGH MEMORY", 0);
}

/* SHORTCUTS: the page over the shortcuts service (shortcuts_view.h); a card without the service says so and the menu stays. */
static void open_shortcuts(void)
{
    int opened = shortcuts_view_open(g_ui);
    if (opened == SHORTCUTS_NO_SERVICE)
        say("SHORTCUTS", "SERVICE NOT LOADED", 0);
    else if (opened == SHORTCUTS_TOO_OLD)
        say("SHORTCUTS", "UPDATE THE SERVICE", 0);
    else if (opened != SHORTCUTS_OPENED)
        say("SHORTCUTS", "NOT OPENED", 0);
}

/* ---- the SETTINGS row ------------------------------------------------------------------------------------------------ */

/* a table, not a chain of compares: the compiler makes a jump table in the code section of such a chain, which the ColdFire image check refuses */
static void (*const root_opens[])(void) = {
    [DKM_ROOT_SAFE] = safe_notice,     [DKM_ROOT_ABOUT] = open_about,
    [DKM_ROOT_HEALTH] = open_health,   [DKM_ROOT_MEMORY] = open_memory,
    [DKM_ROOT_MODULES] = open_modules, [DKM_ROOT_SHORTCUTS] = open_shortcuts,
};

static void root_picked(uint32_t action)
{
    if (action < sizeof root_opens / sizeof root_opens[0])
        root_opens[action]();
}

static void open_main(void *ctx, int32_t arg)
{
    (void)ctx;
    (void)arg;
    read_boot();
    g_ui = dk_ui_core_handle();
    const pages_root root = {safe_why, root_picked};
    if (!pages_root_open(g_ui, &root)) {
        page_refused("DIGIKIT");
        return;
    }
    if (store_boot()->safe != 0 && !g_safe_shown) {
        g_safe_shown = 1;
        safe_notice();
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
