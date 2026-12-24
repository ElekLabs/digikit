/* What the menu knows for ABOUT, HEALTH and MEMORY, and how their views open (page_facts.h). */
#include <stdint.h>
#include <stddef.h>
#include <dk/platform/ui.h>
#include <dk/platform/ui_text.h>
#include <dk/shared/limits.h>
#include "dkrt.h"
#include "module_names.h"
#include "page_facts.h"
#include "menu.h"
#include "pages_view.h"
#include "result_words.h"
#include "say.h"
#include "store.h"
#include "text_builder.h"

/* Diagnostic previews (first 23 bytes of each label) and row counts. */
uint8_t DK_LINES[12][24];
DkrtHealth DK_HEALTH;
uint32_t DK_REDRAWS;
uint32_t DK_POLLS;

static uint32_t g_last, g_calls;
static uint8_t g_health_open; /* the gauge page open is HEALTH, which refreshes */

/* Copies a row's text into a 24-byte array a host reads. */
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

void safe_notice(void)
{
    txt t;
    t_init(&t);
    safe_reason(&t, store_boot()->reason);
    say("SAFE MODE", t.b, 0);
}

/* Why safe mode is on, or NULL. */
const char *safe_why(void)
{
    static txt t;
    if (store_boot()->safe == 0)
        return 0;
    t_init(&t);
    safe_reason(&t, store_boot()->reason);
    return t.b;
}

void page_refused(const char *title)
{
    say(title, "NOT ENOUGH MEMORY", 0);
}

/* What ABOUT shows is read from while it is open. */
typedef struct about_facts {
    dkm_about facts;
    DkrtDiag diag;
    uint32_t
        unlisted[(DKRT_BOOT_ROWS + 31) /
                 32]; /* the boot indices with no file in the store: MODULES cannot show them */
} about_facts;

static uint32_t unlisted_mark(uint32_t *mask)
{
    uint32_t n = store_boot()->count > DKRT_BOOT_ROWS ? DKRT_BOOT_ROWS : store_boot()->count;
    for (uint32_t w = 0; w < (DKRT_BOOT_ROWS + 31) / 32; w++)
        mask[w] = 0;
    uint32_t marked = 0;
    if (store_cut()) /* only a whole scan shows that a file is gone */
        return 0;
    for (uint32_t k = 0; k < n; k++) {
        uint8_t nm[BOOT_NAME_LEN];
        if (dkrt_boot_name(k, nm) != DKRT_OK || !nm[0])
            continue;
        uint32_t i = 0;
        while (i < NENT && !leaf_is(store_row(i)->path, nm))
            i++;
        if (i == NENT) {
            mask[k / 32] |= 1u << (k % 32);
            marked++;
        }
    }
    return marked;
}

static uint32_t unlisted_row(const void *ctx, uint32_t k, char *name, char *result)
{
    const about_facts *a = ctx;
    for (uint32_t i = 0; i < DKRT_BOOT_ROWS; i++) {
        if (!(a->unlisted[i / 32] & 1u << (i % 32)) || k--)
            continue;
        uint8_t nm[BOOT_NAME_LEN];
        if (dkrt_boot_name(i, nm) != DKRT_OK)
            return 0;
        txt t;
        t_init(&t);
        name_of(nm, path_len(nm, BOOT_NAME_LEN - 1), 17, 0, &t);
        copy_text((uint8_t *)name, DKM_UNLISTED_NAME, t.b);
        t_init(&t);
        result_text(&t, store_boot()->states[i], store_boot()->results[i], store_boot()->needs[i],
                    store_boot()->detail[i]);
        copy_text((uint8_t *)result, DKM_UNLISTED_RESULT, t.b);
        return 1;
    }
    return 0;
}

static uint32_t about_row(void *facts, uint32_t i, dkm_row *out)
{
    return dkm_about_row(&((about_facts *)facts)->facts, i, out);
}

void open_about(void)
{
    static const pages_page page = {"ABOUT", 1, 0, about_row};
    static DkrtModule mod;
    /* the boot's modules are matched with the store's files: scan once when MODULES has not (a later scan of MODULES resets its ticks, so not again here) */
    if (STORE == 0)
        scan_store();
    DkrtStatus st;
    dkrt_status(&st);
    read_boot();
    uint32_t loaded = 0;
    for (uint32_t k = 0; dkrt_module(k, &mod) == DKRT_OK; k++)
        loaded += mod.state == DKRT_MOD_LOADED;
    about_facts *a = pages_page_open(menu_ui(), &page, (uint32_t)sizeof *a);
    if (!a) {
        page_refused("ABOUT");
        return;
    }
    dkrt_diag(&a->diag);
    a->facts.unlisted_count = unlisted_mark(a->unlisted);
    a->facts.version = "0.1.0";
    a->facts.safe = safe_why();
    a->facts.diag = &a->diag;
    a->facts.unlisted = unlisted_row;
    a->facts.ctx = a;
    a->facts.runtime = st.runtime;
    a->facts.boot_loaded = store_boot()->loaded;
    a->facts.boot_count = store_boot()->count;
    a->facts.modules_loaded = loaded;
    a->facts.free = st.arena_free;
    a->facts.selection_error = dkrt_selection_count() < 0;
}

static uint32_t health_row(void *facts, uint32_t i, dkm_row *out)
{
    (void)facts;
    return dkm_health_row(&DK_HEALTH, i, out);
}

/* A new health sample, and its rows as lines of text kept for the health proof. */
static void health_read(void)
{
    dkm_row r;
    dkrt_health(&DK_HEALTH);
    for (uint32_t i = 0; i < 12; i++) {
        txt t;
        t_init(&t);
        if (i < dkm_health_row(&DK_HEALTH, i, &r)) {
            t_s(&t, r.label);
            if (r.value[0]) {
                t_c(&t, ' ');
                t_s(&t, r.value);
            }
        }
        keep(DK_LINES[i], t.b);
    }
    DK_REDRAWS++;
}

/* The pools MEMORY shows, as they were at the open. */
typedef struct memory_facts {
    uint32_t count, arena_free;
    DkrtPool pools[];
} memory_facts;

static uint32_t memory_row(void *facts, uint32_t i, dkm_row *out)
{
    const memory_facts *m = facts;
    return dkm_memory_row(m->pools, m->count, m->arena_free, i, out);
}

/* HEALTH refreshes when this many DSP blocks passed (half a second), or every 60 UI passes without the block clock. */
#define H_BLOCKS 750

/* The UI loop's per-pass call while HEALTH is open: a new sample about twice a second without a key press, which the next pass draws; stop when the page was closed. */
void dk_poll(void)
{
    DK_POLLS++;
    if (!g_health_open || !pages_page_is_open()) {
        g_health_open = 0;
        dkrt_poll_remove((uintptr_t)dk_poll);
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
    health_read();
}

void open_health(void)
{
    static const pages_page page = {"HEALTH", 0, 1, health_row};
    health_read();
    g_health_open = 1;
    g_last = 0;
    g_calls = 0;
    if (!pages_page_open(menu_ui(), &page, 0)) {
        g_health_open = 0;
        page_refused("HEALTH");
        return;
    }
    dkrt_poll_add((uintptr_t)dk_poll);
}

void open_memory(void)
{
    static const pages_page page = {"MEMORY", 0, 1, memory_row};
    DkrtPool some[POOL_PAGE];
    uint32_t count = 0, n;
    DkrtStatus st;
    g_health_open = 0;
    dkrt_heap_refresh(); /* a current heap sample for the RAM row (at most twice a second) */
    while ((n = dkrt_capacity(some, count, POOL_PAGE)) != 0)
        count += n;
    memory_facts *m =
        pages_page_open(menu_ui(), &page, (uint32_t)(sizeof *m + count * sizeof(DkrtPool)));
    if (!m) {
        page_refused("MEMORY");
        return;
    }
    uint32_t at = 0;
    while (at < count && (n = dkrt_capacity(m->pools + at, at, count - at)) != 0)
        at += n;
    dkrt_status(&st);
    m->count = at;
    m->arena_free = st.arena_free;
}
