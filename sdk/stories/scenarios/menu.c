/* Scenario: MODULES, every state of the list. The frames are drawn by the device's own view (runtime/apps/digikit-menu/src/browser_view.c over browser_screen.c and rows_screen.c) on the real model
   (Browser, Selection and ApplyRun, the `dkm_*` symbols: packages/dkstories/src/menu_story.rs). What is the story's own is the card (its modules, the store's state, safe mode), the runtime's one job
   and the view pool (view_stub.h). The stock dialogs have no picture: a step answers them. */
#include <dk/shared/module_words.h>
#include <dk/ui/ui.h>
#include "../stories.h"
#include "view_stub.h"
#include "../../../runtime/apps/digikit-menu/src/menu_view.c"
#include "../../../runtime/apps/digikit-menu/src/browser_view.c"
#include "../../../runtime/apps/digikit-menu/src/dkm_apply.h"

/* ---- the card ---- */
enum { MENU_CARD_MAX = 4 };
typedef struct menu_card_module {
    const char *path; /* NULL ends the card */
    const char *name; /* the name of the file's header, NULL for a file without one */
    uint8_t category, saved, loaded, too_big, settings;
    const char *needs;    /* the missing module of one that did not load */
    uint8_t incompatible; /* built for another runtime */
} menu_card_module;

typedef struct menu_card {
    uint32_t store; /* browser_store_text's: 1 read */
    uint32_t safe;
    menu_card_module module[MENU_CARD_MAX + 1];
} menu_card;

/* What the story does after MODULES opened: a key tapped (a DK_KEY_*), or one of these. */
enum {
    MENU_APPLY = 100, /* YES to the dialog NO asked: the selection is saved and the run planned */
    MENU_TAKEN,       /* the runtime's job slot is taken at the next pass */
    MENU_PASS,        /* one UI pass of the run */
    MENU_JOB_OK,      /* the queued job ends well, and a pass sees it */
    MENU_JOB_FAILS,   /* the queued job is refused */
    MENU_PARTIAL,     /* the store's list came back full */
    MENU_UNREAD,      /* a scan that could not read the needs of the card's first module */
    MENU_HELD         /* the runtime holds the card's first module until a restart */
};

static struct {
    const menu_card *card;
    uint32_t count;
    uint8_t saved[DKRT_SCAN_MAX], loaded[DKRT_SCAN_MAX];
    int taken, partial, unread, held;
    int32_t result; /* what the queued job answers: 1 while it runs */
    uint32_t op;
    const uint8_t *job;
} menu_fake;

static const uint8_t *menu_path_of(void *ctx, uint32_t i)
{
    (void)ctx;
    return (const uint8_t *)menu_fake.card->module[i].path;
}

/* the card's saved list: the paths of the modules marked saved */
static int32_t menu_saved_count(void *ctx)
{
    int32_t n = 0;
    (void)ctx;
    for (uint32_t i = 0; i < menu_fake.count; i++)
        n += menu_fake.saved[i];
    return n;
}

static int32_t menu_saved_path(void *ctx, uint32_t k, uint8_t *out)
{
    (void)ctx;
    for (uint32_t i = 0; i < menu_fake.count; i++) {
        if (menu_fake.saved[i] && !k--) {
            const uint8_t *p = menu_path_of(0, i);
            uint32_t n = 0;
            for (; p[n]; n++)
                out[n] = p[n];
            out[n] = 0;
            return DKRT_OK;
        }
    }
    return DKRT_E_NOT_FOUND;
}

/* a story marks what is saved itself (menu_apply) */
static int32_t menu_saved_done(void *ctx)
{
    (void)ctx;
    return DKRT_OK;
}

static int32_t menu_saved_add(void *ctx, const uint8_t *path)
{
    (void)path;
    return menu_saved_done(ctx);
}

/* the card holds the files of its modules */
static int32_t menu_saved_file(void *ctx, const uint8_t *path)
{
    (void)ctx;
    for (uint32_t i = 0; i < menu_fake.count; i++) {
        const uint8_t *p = menu_path_of(0, i);
        uint32_t k = 0;
        while (p[k] && p[k] == path[k])
            k++;
        if (!p[k] && !path[k])
            return DKRT_OK;
    }
    return DKRT_E_NOT_FOUND;
}

static int menu_partial(void *ctx)
{
    (void)ctx;
    return menu_fake.partial;
}

static uint32_t menu_needs_unread(void *ctx, uint32_t i)
{
    (void)ctx;
    return menu_fake.unread && i == 0;
}

static void menu_scan(void)
{
    static const dkm_saved_list saved = {menu_saved_count,
                                         menu_saved_path,
                                         menu_saved_done,
                                         menu_saved_add,
                                         menu_saved_done,
                                         menu_saved_file,
                                         0};
    const dkm_scan scan = {menu_fake.count,   menu_path_of,      menu_fake.loaded,
                           menu_needs_unread, menu_fake.partial, 0};
    dkm_selection_read(dkm_selection_get(), &saved);
    dkm_selection_load(dkm_selection_get(), &scan);
}

static uint32_t menu_len(const char *s)
{
    uint32_t n = 0;
    while (s[n])
        n++;
    return n;
}

static uint32_t menu_count(void *ctx)
{
    (void)ctx;
    return menu_fake.card->store == 1 ? menu_fake.count : 0;
}

static void menu_entry(void *ctx, uint32_t i, dkm_entry *out, uint8_t *checked)
{
    const menu_card_module *m = &menu_fake.card->module[i];
    const uint32_t len = menu_len(m->path);
    uint32_t start = 0;
    (void)ctx;
    for (uint32_t k = 0; k < len; k++)
        if (m->path[k] == '/')
            start = k + 1;
    *out = (dkm_entry){0};
    out->id = m->path;
    out->id_len = len;
    out->name = m->name ? m->name : m->path + start;
    out->name_len = m->name ? menu_len(m->name) : len - start - 4; /* ".dkm" */
    out->category = m->category;
    out->too_big = m->too_big;
    out->incompatible = m->incompatible;
    out->restart = menu_fake.held && i == 0;
    out->settings = m->settings;
    *checked =
        (uint8_t)dkm_selection_entry(dkm_selection_get(), dkm_apply_get(), i, m->path, len, out);
}

static int32_t menu_fits(void *ctx, const uint8_t *ticked)
{
    (void)ticked;
    const menu_card_module *m = ctx;
    return !m->too_big && !m->incompatible;
}

static void menu_toggle(void *ctx, uint32_t i)
{
    (void)ctx;
    if (!dkm_apply_running(dkm_apply_get()))
        dkm_selection_toggle(dkm_selection_get(), i, menu_fits, (void *)&menu_fake.card->module[i]);
}

static void menu_info(void *ctx, uint32_t i, dkm_info *out)
{
    const menu_card_module *m = &menu_fake.card->module[i];
    (void)ctx;
    out->author = "DIGIKIT";
    out->size = "20K";
    out->dsp = m->incompatible ? "" : "3%";
    out->cpu = m->incompatible ? "" : "1%";
    out->needs = m->needs && !menu_fake.loaded[i] ? m->needs : "";
    out->reason = m->incompatible ? "BUILT FOR 0.19.0" : m->too_big ? "CPU 900K > 412K FREE" : "";
    out->version = 0x000100;
    out->has_version = 1;
    out->fit = m->incompatible ? 2 : m->too_big;
    out->fit_unknown = (uint8_t)dkm_selection_fit_unknown(dkm_selection_get(), i);
}

static void menu_settings(void *ctx, uint32_t i)
{
    (void)ctx;
    (void)i;
}

static int menu_back(void *ctx)
{
    uint32_t changes;
    (void)ctx;
    return dkm_selection_leave(dkm_selection_get(), menu_fake.card->safe, &changes) !=
           DKM_LEAVE_CLOSE;
}

static int menu_locked(void *ctx)
{
    (void)ctx;
    return (int)dkm_apply_running(dkm_apply_get());
}

static const char *menu_empty(void *ctx)
{
    (void)ctx;
    return browser_store_text(menu_fake.card->store, menu_fake.count);
}

static int menu_safe(void *ctx)
{
    (void)ctx;
    return (int)menu_fake.card->safe;
}

/* ---- the runtime's job ---- */
static int32_t menu_job_start(void *ctx, uint32_t op, const uint8_t *path)
{
    (void)ctx;
    if (menu_fake.taken)
        return DKRT_E_BUSY;
    menu_fake.op = op;
    menu_fake.job = path;
    menu_fake.result = 1;
    return DKRT_OK;
}

static int32_t menu_job_finished(void *ctx, int32_t *result)
{
    (void)ctx;
    if (menu_fake.result > 0)
        return 0;
    *result = menu_fake.result;
    return 1;
}

static void menu_pass(void)
{
    const dkm_jobs jobs = {menu_job_start, menu_job_finished, 0};
    int32_t code;
    const uint32_t step = dkm_apply_poll(dkm_apply_get(), &jobs, &code);
    if (step == DKM_STEP_NEXT || step == DKM_STEP_DONE || step == DKM_STEP_FAILED)
        menu_scan();
    browser_view_refresh();
}

/* the job's module is loaded or not as the job said */
static void menu_job_done(void)
{
    for (uint32_t i = 0; i < menu_fake.count; i++) {
        const char *p = menu_fake.card->module[i].path;
        uint32_t k = 0;
        while (p[k] && p[k] == (char)menu_fake.job[k])
            k++;
        if (!p[k] && !menu_fake.job[k])
            menu_fake.loaded[i] = (menu_fake.op & ~(uint32_t)DKRT_LIVE_MORE) == DKRT_LIVE_LOAD;
    }
    menu_fake.result = DKRT_OK;
    menu_pass();
}

static void menu_apply(void)
{
    const uint8_t *ticked = dkm_selection_ticked(dkm_selection_get());
    for (uint32_t i = 0; i < menu_fake.count; i++)
        menu_fake.saved[i] = ticked[i];
    dkm_apply_plan(dkm_apply_get(), dkm_selection_get(), menu_fake.card->safe, menu_path_of, 0);
    dkm_selection_saved(dkm_selection_get());
    browser_view_refresh();
}

static void menu_tap(uint32_t control)
{
    dk_input_event e = {.kind = DK_INPUT_KEY, .control = control, .flags = DK_INPUT_FLAG_DOWN};
    story_view.input(story_view.arg, &e);
    e.flags = DK_INPUT_FLAG_TAP;
    story_view.input(story_view.arg, &e);
}

/* MODULES opened on `card`, the steps (0 ends them), one frame. */
static void menu_frame(const dk_canvas *c, const menu_card *card, const uint8_t *steps)
{
    static const browser_source source = {menu_count,    menu_entry,   menu_toggle, menu_info,
                                          menu_settings, menu_back,    menu_locked, menu_empty,
                                          menu_safe,     menu_partial, 0,           0};
    menu_fake.card = card;
    menu_fake.count = 0;
    menu_fake.taken = 0;
    menu_fake.partial = 0;
    menu_fake.unread = 0;
    menu_fake.held = 0;
    for (uint32_t i = 0; card->module[i].path; i++, menu_fake.count++) {
        menu_fake.saved[i] = card->module[i].saved;
        menu_fake.loaded[i] = card->module[i].loaded;
    }
    dkm_apply_stop(dkm_apply_get());
    menu_scan();
    browser_view_open(0, &source);
    for (; steps && *steps; steps++) {
        if (*steps == MENU_APPLY)
            menu_apply();
        else if (*steps == MENU_TAKEN)
            menu_fake.taken = 1;
        else if (*steps == MENU_PARTIAL) {
            menu_fake.partial = 1;
            browser_view_refresh();
        } else if (*steps == MENU_HELD) {
            menu_fake.held = 1;
            browser_view_refresh();
        } else if (*steps == MENU_UNREAD) {
            menu_fake.unread = 1;
            menu_scan();
        } else if (*steps == MENU_PASS)
            menu_pass();
        else if (*steps == MENU_JOB_OK)
            menu_job_done();
        else if (*steps == MENU_JOB_FAILS) {
            menu_fake.result = DKRT_E_BUSY;
            menu_pass();
        } else {
            menu_tap(*steps);
            story_view.draw(story_view.arg,
                            c); /* the device draws between keys, which tells a page its lines */
        }
    }
    story_view.draw(story_view.arg, c);
    browser_view_close();
    story_view.closed(story_view.arg); /* the pool's sweep: the view's memory is freed */
}

/* ---- the cards: BOOT (the boot screen tool) is the module under the cursor ---- */
#define BOOT(...) {"modules/tool/digikit-bootscreen.dkm", "Boot Screen", __VA_ARGS__}
#define OTHERS                                                                                     \
    {"modules/fx/digikit-freqshift.dkm", "Frequency Shifter", DKRT_SCAN_CAT_FX, 1, 1, 0, 0, 0, 0}, \
        {"modules/machine/digikit-pluck.dkm", "PLUCK", DKRT_SCAN_CAT_MACHINES, 0, 0, 0, 0, 0, 0}

static const menu_card card_loaded = {1, 0, {BOOT(DKRT_SCAN_CAT_TOOLS, 1, 1, 0, 1, 0, 0), OTHERS}};
static const menu_card card_unticked = {
    1, 0, {BOOT(DKRT_SCAN_CAT_TOOLS, 0, 0, 0, 0, 0, 0), OTHERS}};
static const menu_card card_too_big = {1, 0, {BOOT(DKRT_SCAN_CAT_TOOLS, 0, 0, 1, 0, 0, 0), OTHERS}};
static const menu_card card_incompatible = {
    1,
    0,
    {{"modules/tool/digikit-bootscreen.dkm", "Boot Screen", DKRT_SCAN_CAT_TOOLS, 0, 0, 0, 0, 0, 1},
     OTHERS}};
static const menu_card card_not_loaded = {
    1, 0, {BOOT(DKRT_SCAN_CAT_TOOLS, 1, 0, 0, 0, "USB-BULK", 0), OTHERS}};
static const menu_card card_unsaved_loaded = {
    1, 0, {BOOT(DKRT_SCAN_CAT_TOOLS, 0, 1, 0, 0, 0, 0), OTHERS}};
static const menu_card card_safe = {1, 1, {BOOT(DKRT_SCAN_CAT_TOOLS, 1, 0, 0, 0, 0, 0), OTHERS}};
static const menu_card card_empty = {1, 0, {{0}}};
/* a file packed without a name shows its file name */
static const menu_card card_unnamed = {
    1, 0, {{"modules/tool/digikit-remote.dkm", 0, DKRT_SCAN_CAT_TOOLS, 1, 1, 0, 0, 0, 0}, OTHERS}};
static const menu_card card_no_store = {2, 0, {{0}}};
static const menu_card card_read_error = {
    3, 0, {BOOT(DKRT_SCAN_CAT_TOOLS, 0, 0, 0, 0, 0, 0), OTHERS}};
static const menu_card card_bad_store = {4, 0, {{0}}};

/* ---- the frames ---- */
#define APPLY DK_KEY_YES, DK_KEY_NO, MENU_APPLY
#define MENU_FRAME(name, card, ...)                                                                \
    static void name(const dk_canvas *c)                                                           \
    {                                                                                              \
        static const uint8_t steps[] = {__VA_ARGS__, 0};                                           \
        menu_frame(c, &card, steps);                                                               \
    }

MENU_FRAME(menu_loaded, card_loaded, 0)
MENU_FRAME(menu_name_long, card_loaded, DK_KEY_DOWN)
MENU_FRAME(menu_name_none, card_unnamed, 0)
MENU_FRAME(menu_will_load, card_unticked, DK_KEY_YES)
MENU_FRAME(menu_will_unload, card_loaded, DK_KEY_YES)
MENU_FRAME(menu_too_big, card_too_big, 0)
MENU_FRAME(menu_not_compatible, card_incompatible, 0)
MENU_FRAME(menu_info_not_compatible, card_incompatible, DK_KEY_RIGHT, DK_KEY_DOWN, DK_KEY_YES,
           DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN)
MENU_FRAME(menu_restart_needed, card_loaded, MENU_HELD)
MENU_FRAME(menu_not_loaded, card_not_loaded, 0)
MENU_FRAME(menu_unloads_at_restart, card_unsaved_loaded, 0)
MENU_FRAME(menu_waiting, card_loaded, APPLY, MENU_TAKEN, MENU_PASS)
MENU_FRAME(menu_unloading, card_loaded, APPLY, MENU_PASS)
MENU_FRAME(menu_loading, card_unticked, APPLY, MENU_PASS)
MENU_FRAME(menu_applied, card_unticked, APPLY, MENU_PASS, MENU_JOB_OK)
MENU_FRAME(menu_failed, card_unticked, APPLY, MENU_PASS, MENU_JOB_FAILS)
MENU_FRAME(menu_pending, card_loaded, DK_KEY_YES, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_YES)
MENU_FRAME(menu_safe_mode, card_safe, 0)
MENU_FRAME(menu_partial_list, card_loaded, MENU_PARTIAL)
MENU_FRAME(menu_card_empty, card_empty, 0)
MENU_FRAME(menu_store_none, card_no_store, 0)
MENU_FRAME(menu_store_read_error, card_read_error, 0)
MENU_FRAME(menu_store_bad, card_bad_store, 0)
MENU_FRAME(menu_panel_settings, card_loaded, DK_KEY_RIGHT)
MENU_FRAME(menu_panel_load, card_unticked, DK_KEY_RIGHT)
MENU_FRAME(menu_panel_sort, card_loaded, DK_KEY_LEFT)
MENU_FRAME(menu_info_loaded, card_loaded, DK_KEY_RIGHT, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_YES)
MENU_FRAME(menu_info_needs, card_not_loaded, DK_KEY_RIGHT, DK_KEY_DOWN, DK_KEY_YES, DK_KEY_DOWN,
           DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN)

MENU_FRAME(menu_info_fit_unknown, card_unticked, MENU_UNREAD, DK_KEY_RIGHT, DK_KEY_DOWN, DK_KEY_YES,
           DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN)

static const dk_story menu_stories[] = {
    {"menu-status-loaded", menu_loaded, 0, "MODULES: a loaded module", DK_STORY_SCREEN},
    {"menu-name-long", menu_name_long, 0,
     "MODULES: the longest module name (17 characters) in the block under the cursor",
     DK_STORY_SCREEN},
    {"menu-name-none", menu_name_none, 0, "MODULES: a file without a name shows its file name",
     DK_STORY_SCREEN},
    {"menu-status-will-load", menu_will_load, 0, "MODULES: YES on a module that is not loaded",
     DK_STORY_SCREEN},
    {"menu-status-will-unload", menu_will_unload, 0, "MODULES: YES on a loaded module",
     DK_STORY_SCREEN},
    {"menu-status-too-big", menu_too_big, 0, "MODULES: a module that does not fit",
     DK_STORY_SCREEN},
    {"menu-status-not-compatible", menu_not_compatible, 0,
     "MODULES: a module built for another runtime: it keeps its name and kind", DK_STORY_SCREEN},
    {"menu-info-not-compatible", menu_info_not_compatible, 0,
     "MODULES: INFO of a module built for another runtime says which", DK_STORY_SCREEN},
    {"menu-status-restart-needed", menu_restart_needed, 0,
     "MODULES: a module the runtime holds until the device restarts", DK_STORY_SCREEN},
    {"menu-status-not-loaded", menu_not_loaded, 0,
     "MODULES: a saved module this boot did not load: its check is off", DK_STORY_SCREEN},
    {"menu-status-unloads-at-restart", menu_unloads_at_restart, 0,
     "MODULES: a loaded module the saved selection does not have", DK_STORY_SCREEN},
    {"menu-status-waiting", menu_waiting, 0, "MODULES, applying: the runtime's job slot is taken",
     DK_STORY_SCREEN},
    {"menu-status-unloading", menu_unloading, 0, "MODULES, applying: the unload runs",
     DK_STORY_SCREEN},
    {"menu-status-loading", menu_loading, 0, "MODULES, applying: the load runs", DK_STORY_SCREEN},
    {"menu-applied", menu_applied, 0, "MODULES: the frame after the run's last job ended well",
     DK_STORY_SCREEN},
    {"menu-not-applied", menu_failed, 0,
     "MODULES behind the dialogs of a refused job: saved, not loaded", DK_STORY_SCREEN},
    {"menu-pending", menu_pending, 0,
     "MODULES: two changes ticked, the state in which NO asks APPLY 2 CHANGES?", DK_STORY_SCREEN},
    {"menu-safe-mode", menu_safe_mode, 0,
     "MODULES in safe mode: the bar at the foot, the saved module not loaded", DK_STORY_SCREEN},
    {"menu-partial-list", menu_partial_list, 0,
     "MODULES when the list may not hold every module of the card: the bar at the foot",
     DK_STORY_SCREEN},
    {"menu-store-empty", menu_card_empty, 0, "MODULES on a card with no module", DK_STORY_SCREEN},
    {"menu-store-none", menu_store_none, 0, "MODULES with no store", DK_STORY_SCREEN},
    {"menu-store-read-error", menu_store_read_error, 0,
     "MODULES when the store or the selection cannot be read", DK_STORY_SCREEN},
    {"menu-store-bad", menu_store_bad, 0, "MODULES on a bad store", DK_STORY_SCREEN},
    {"menu-panel-settings", menu_panel_settings, 0,
     "MODULES: RIGHT on a loaded module with a settings page", DK_STORY_SCREEN},
    {"menu-panel-load", menu_panel_load, 0, "MODULES: RIGHT on a module that is not loaded",
     DK_STORY_SCREEN},
    {"menu-panel-sort", menu_panel_sort, 0, "MODULES: LEFT, the sort and filter panel",
     DK_STORY_SCREEN},
    {"menu-info", menu_info_loaded, 0, "MODULES: INFO of a loaded module", DK_STORY_SCREEN},
    {"menu-info-needs", menu_info_needs, 0,
     "MODULES: INFO of a module that did not load, scrolled to what it needs", DK_STORY_SCREEN},
    {"menu-info-fit-unknown", menu_info_fit_unknown, 0,
     "MODULES: INFO of a module whose fit cannot be said", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_menu(unsigned *count)
{
    *count = (unsigned)(sizeof menu_stories / sizeof menu_stories[0]);
    return menu_stories;
}
