/* dkm_apply.h: the pending selection and the apply of the DIGIKIT menu, as the system package defines them. The rules are Rust (`dkrt-menu-list`: `Selection`, `ApplyRun`); the menu makes the
   runtime calls and the dialogs. There is one of each (dkm_selection_get, dkm_apply_get), so a view that closes never loses a run. Package-internal, not part of the runtime's ABI; hand-written. */
#ifndef DKM_APPLY_H
#define DKM_APPLY_H
#include <stdint.h>
#include "dkm_browser.h"

typedef struct dkm_selection dkm_selection;
typedef struct dkm_apply dkm_apply;

dkm_selection *dkm_selection_get(void);
dkm_apply *dkm_apply_get(void);

/* The module files under modules/ that the last dkrt_scan found in the store, including those past what it could give; DKM_TOTAL_UNKNOWN when that is not known (core/runtime package/scan). */
uint32_t dkm_scan_total(void);

/* The menu's last scan. `total`: the module files the store holds (dkm_scan_total), more than `count` when the scan could not hold them all, DKM_TOTAL_UNKNOWN when it is not known.
   `path` gives the NUL ended store path of row `i`; `loaded` has one byte per row (0, 1 loaded or 2 still loading) and is read by the load only. */
#define DKM_TOTAL_UNKNOWN 0xffffffffu
typedef struct dkm_scan {
    uint32_t count, total;
    const uint8_t *(*path)(void *ctx, uint32_t i);
    const uint8_t *loaded;
    void *ctx;
} dkm_scan;

/* The saved selection as the runtime keeps it (dkrt_selection_*): the paged list. A draft that is not committed changes nothing. */
typedef struct dkm_saved_list {
    int32_t (*count)(void *ctx);
    int32_t (*path)(void *ctx, uint32_t k, uint8_t *out);
    int32_t (*begin)(void *ctx);
    int32_t (*add)(void *ctx, const uint8_t *path);
    int32_t (*commit)(void *ctx);
    void *ctx;
} dkm_saved_list;

/* A fresh scan: the ticks start as the saved ones. OK, or the error of the saved list, after which the selection holds nothing and is not savable. */
int32_t dkm_selection_load(dkm_selection *s, const dkm_scan *scan, const dkm_saved_list *list);
/* Writes the saved list with the user's edits applied: it drops only what was unticked, and a path that was saved at the load and had no file in a whole scan; one saved since stays. `scan` is the one of the load. OK (also when
   nothing was read, and nothing is written) or the first error, after which the saved list is as it was. */
int32_t dkm_selection_save(const dkm_selection *s, const dkm_scan *scan,
                           const dkm_saved_list *list);
/* The card could not be read: the selection holds nothing and is not savable. */
void dkm_selection_unread(dkm_selection *s);
/* 1 when the card and the saved selection were read. */
uint32_t dkm_selection_savable(const dkm_selection *s);
/* YES on module `i`: unticks a checked one, else ticks it unless its path is too long to be saved and if `fits(ctx, ticked)` (the ticks with the new one) says so. A refusal changes nothing. */
enum { DKM_TOGGLE_DOES_NOT_FIT = 0, DKM_TOGGLE_DONE = 1, DKM_TOGGLE_PATH_TOO_LONG = 2 };
uint32_t dkm_selection_toggle(dkm_selection *s, uint32_t i,
                              int32_t (*fits)(void *ctx, const uint8_t *ticked), void *ctx);
/* What the selection and the run know of module `i`, whose store path is the `len` bytes at `path`: fills `loaded`, `pending`, `mismatch` and `busy` of `out`; returns the check mark. */
uint32_t dkm_selection_entry(const dkm_selection *s, const dkm_apply *run, uint32_t i,
                             const char *path, uint32_t len, dkm_entry *out);
uint32_t dkm_selection_is_ticked(const dkm_selection *s, uint32_t i);
const uint8_t *dkm_selection_ticked(const dkm_selection *s); /* DKRT_SCAN_MAX bytes, entry order */
void dkm_selection_discard(dkm_selection *s);
void dkm_selection_saved(dkm_selection *s); /* the ticks are the saved selection now */

/* What NO does: close, or ask; the changes into *n. */
enum { DKM_LEAVE_CLOSE = 0, DKM_LEAVE_ASK = 1, DKM_LEAVE_ASK_RESTART = 2 };
uint32_t dkm_selection_leave(const dkm_selection *s, uint32_t safe, uint32_t *n);

uint32_t dkm_apply_running(const dkm_apply *run);
/* The jobs for the changes (before dkm_selection_saved): restart (safe mode), nothing to do, or a run to poll. */
enum { DKM_PLAN_RESTART = 0, DKM_PLAN_NOTHING = 1, DKM_PLAN_RUN = 2 };
uint32_t dkm_apply_plan(dkm_apply *run, const dkm_selection *s, uint32_t safe,
                        const uint8_t *(*path)(void *ctx, uint32_t i), void *ctx);

/* The runtime's live job. `finished` returns 1 with *result written, 0 while the job runs. */
typedef struct dkm_jobs {
    int32_t (*start)(void *ctx, uint32_t op, const uint8_t *path);
    int32_t (*finished)(void *ctx, int32_t *result);
    void *ctx;
} dkm_jobs;

/* One UI pass. CHANGED: a row's word changed. NEXT, DONE: a job ended well, scan again (DONE: the run is over). FAILED: the run is over, *code is why and dkm_apply_path the job. */
enum {
    DKM_STEP_IDLE = 0,
    DKM_STEP_RUNNING = 1,
    DKM_STEP_CHANGED = 2,
    DKM_STEP_NEXT = 3,
    DKM_STEP_DONE = 4,
    DKM_STEP_FAILED = 5
};
uint32_t dkm_apply_poll(dkm_apply *run, const dkm_jobs *jobs, int32_t *code);
void dkm_apply_stop(dkm_apply *run);
/* The NUL ended store path of the job the run is on or ended on, or NULL. */
const uint8_t *dkm_apply_path(const dkm_apply *run);

#endif
