/* Leaving MODULES: the APPLY n CHANGES? question, the save and the live run of unloads and loads (apply_flow.h). */
#include <stdint.h>
#include <stddef.h>
#include <dk/platform/ui.h>
#include "dkrt.h"
#include "apply_flow.h"
#include "browser_view.h"
#include "dkm_apply.h"
#include "module_names.h"
#include "module_settings.h"
#include "result_words.h"
#include "say.h"
#include "store.h"
#include "text_builder.h"

static void live_poll(void);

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

/* 1 while the view the run started in is open: the end of the run closes that one only. One that a page key closed and the user opened again stays. */
static uint8_t g_run_view;

void browser_closed(void *ctx)
{
    (void)ctx;
    g_run_view = 0;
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
    if (g_run_view)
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

/* Saves the selection, unless it was not read from a complete scan: then the saved one stays as it is. Leaving safe mode restarts (dkrt_restart returns only when it refuses); every other change runs live: the unloads, then the loads, polled from the UI loop. */
static void apply(void)
{
    dkm_selection *sel = dkm_selection_get();
    int32_t r = dkm_selection_savable(sel) ? write_selection() : DKRT_OK;
    if (r != DKRT_OK) {
        fail_text("NOT SAVED", r);
        return;
    }
    dkm_apply *run = dkm_apply_get();
    uint32_t plan = dkm_apply_plan(run, sel, store_boot()->safe != 0, path_of, 0);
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
    g_run_view = (uint8_t)browser_view_is_open();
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
int browser_back(void *ctx)
{
    (void)ctx;
    uint32_t n;
    uint32_t leave = dkm_selection_leave(dkm_selection_get(), store_boot()->safe != 0, &n);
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
