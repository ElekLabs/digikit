/* Host test of the view pool of core/ui (src/view_pool.h, the Rust crate dkrt-ui-views that core/ui links) over a fake of the firmware side (`ui_view_fw`). */
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "../../../src/owner_call.h"
#include "../../../src/view_pool.h"
#include "key_capture_rig.h"

#define TAGS 8

/* the runtime's running source (tests/c/owner_runtime.c) */
uint32_t rt_source(void);
void rt_set_source(uint32_t s);

/* The pool is the Rust owner's (src/views_pool.rs): the harness holds a pointer and reads nothing of the pool's slots (a cookie's count comes from the last handle of the slot). */
ui_views *dkui_views_pool(void);
/* the cookie of a handle's view, packed by the crate's SlotCookie */
uint32_t dkui_view_cookie(uint32_t slot, uintptr_t handle);
static ui_views *pool;
static ui_defer defer;
static int defer_starts, key_is_down;
static int
    key_mode; /* what the key callback does on a press: 0 nothing, 1 open a view (tag 5), 2 close the view `self_handle` */
static uintptr_t self_handle, opened_handle;
static ui_view_fw fake;
/* core/input's KeyCapture, the real one (the Rust crate dkrt-input-keys, reached through key_capture_rig.h): the fake firmware's key seams are its verbs */
static int draws[TAGS], keys[TAGS], closed[TAGS];
/* the running source inside each kind of callback of view `tag` (SC_KEY, SC_INPUT, SC_DRAW, SC_CLOSED) */
static uint32_t seen[4][TAGS];
static uint32_t last_key[TAGS], last_flags[TAGS];
static int key_result;
static int inputs[TAGS];
static dk_input_event last_input[TAGS];
static int input_result;
static int pushes, closes, invalidates, push_fails, poll_fails, poll_starts;
static uint32_t pushed_overlay;
static uint32_t close_log[16];
static int close_n;
static int reopen_tag = -1;
static uintptr_t reopened;
static uint32_t last_canvas_w;
/* the view on top of the fake firmware's stack (a word `f_push` gave, or any other for a stock view); 0: the stack is empty */
static uint32_t fw_top;
/* the log events the pool asked for: (kind, owner, a, b) in order */
static uint32_t ev[16][5];
static int ev_n;

/* The order of what ran: callbacks of the modules and calls to the firmware side, each as kind << 8 | tag (callbacks) or slot (firmware side) */
enum { T_DRAW = 1, T_KEY, T_INPUT, T_CLOSED, T_PUSH, T_CLOSE, T_OPENED, T_GONE };
static uint32_t trace[64];
static int trace_n;
static void tr(uint32_t kind, uint32_t arg)
{
    if (trace_n < 64)
        trace[trace_n++] = kind << 8 | (arg & 0xff);
}

/* The identity of a view (`id` of the desc): a module string. Every open of the harness gets its own, unless a test names one (vw_open_id). */
#define IDS 96
static char id_text[IDS][8];
static int ids_next;
static const char *id_named(int n)
{
    snprintf(id_text[n], sizeof id_text[n], "id%d", n);
    return id_text[n];
}
static const char *id_fresh(void)
{
    return id_named(32 + ids_next++ % (IDS - 32));
}
static void d_draw(void *arg, const dk_canvas *c);
static int32_t d_input(void *arg, const dk_input_event *e);
static void d_closed(void *arg);
static void d_tick(void *arg);
static int ticks[TAGS];
static uint32_t tick_source[TAGS];
/* a desc of the harness: the view `tag` with its own id, and the callbacks asked for */
static dk_ui_view_desc mk(uint32_t flags, int tag, int with_input, int with_closed)
{
    dk_ui_view_desc d = {0};
    d.size = sizeof d;
    d.id = id_fresh();
    d.flags = flags;
    d.draw = d_draw;
    d.input = with_input ? d_input : 0;
    d.closed = with_closed ? d_closed : 0;
    d.arg = (void *)(intptr_t)tag;
    return d;
}

/* The last handle that each slot was given: the count of a cookie is taken from it (a handle is count << 8 | slot + 1). Every open of the harness goes through pool_open. */
static uintptr_t slot_handle[DK_UI_VIEWS];
static int32_t last_status;
static uintptr_t pool_open(uintptr_t owner, const dk_ui_view_desc *d)
{
    uintptr_t h = 0;
    last_status = ui_views_open(pool, owner, d, &h);
    if (h)
        slot_handle[(h & 0xff) - 1] = h;
    return h;
}

/* What a callback does when it runs: a script per (kind of callback, tag), up to SC_STEPS steps in order. The kind SC_PUSH is the push of the firmware side (the tag is the slot). The results
   of the steps that give one (open: the handle, close_owner: the count, the firmware calls: what they answer) are listed in the order they came. */
enum { SC_KEY, SC_INPUT, SC_DRAW, SC_CLOSED, SC_PUSH, SC_KINDS };
enum {
    OP_END,
    OP_OPEN,        /* a: owner, tag: tag of the new view (key and closed set), flags */
    OP_CLOSE,       /* a: handle */
    OP_CLOSE_OWNER, /* a: owner */
    OP_FAIL_PUSH,   /* a: 0 or 1 */
    OP_FW_DRAW,     /* the firmware calls draw of slot a */
    OP_FW_KEY,      /* ... key of slot a with a named key and flags */
    OP_FW_ENCODER,  /* ... encoder of slot a */
    OP_FW_GONE      /* ... gone of slot a */
};
#define SC_STEPS 4
typedef struct sc_step {
    int op;
    uintptr_t a;
    int tag;
    uint32_t flags;
} sc_step;
static sc_step script[SC_KINDS][TAGS][SC_STEPS];
static uintptr_t sc_res[16];
static int sc_res_n;
static void sc_run(int kind, int tag);

/* Panel codes 10 to 58 name the logical keys 1 to DK_KEY_COUNT in order (code = key + 9); every other code has none (core/input tracks the indices below 64). */
dk_key ui_key_of_code(uint32_t code)
{
    return code >= 10 && code < 10 + DK_KEY_COUNT ? (dk_key)(code - 9) : DK_KEY_NONE;
}

static void defer_noop(void *ctx, uint32_t arg)
{
    (void)ctx;
    (void)arg;
}

static int32_t defer_start(void *ctx)
{
    (void)ctx;
    defer_starts++;
    return 0;
}

static int32_t f_poll_start(void *fw)
{
    (void)fw;
    poll_starts++;
    return poll_fails ? -8 : 0;
}

static uint32_t f_push(void *fw, uint32_t slot, int overlay)
{
    (void)fw;
    pushes++;
    tr(T_PUSH, slot);
    sc_run(SC_PUSH, (int)slot);
    if (push_fails)
        return 0;
    if (overlay)
        pushed_overlay |= 1u << slot;
    return 0x1000 + slot;
}
static void f_close(void *fw, uint32_t view)
{
    (void)fw;
    closes++;
    tr(T_CLOSE, view - 0x1000);
    if (close_n < 16)
        close_log[close_n++] = view;
}
static void f_emit(void *fw, uint32_t kind, uint32_t flags, uintptr_t owner, uint32_t a, uint32_t b)
{
    (void)fw;
    if (kind == DK_LOG_VIEW_OPENED)
        tr(T_OPENED, b);
    else if (kind == DK_LOG_VIEW_CLOSED)
        tr(T_GONE, a);
    if (ev_n < 16) {
        ev[ev_n][0] = kind;
        ev[ev_n][1] = (uint32_t)owner;
        ev[ev_n][2] = a;
        ev[ev_n][3] = b;
        ev[ev_n][4] = flags;
        ev_n++;
    }
}

static uint32_t f_top_view(void *fw)
{
    (void)fw;
    return fw_top;
}

static int32_t f_new_down(void *fw, uint32_t code, uint32_t flags)
{
    (void)fw;
    (void)flags;
    return hk_new_down(code);
}
/* is the logical key down: the capture table has an entry for its panel code (code = key + 9 here) */
static int32_t f_key_down(void *fw, uint32_t key)
{
    (void)fw;
    return hk_receiver(key + 9) != 0;
}
static void f_claim(void *fw, uint32_t code, uint32_t cookie)
{
    (void)fw;
    hk_claim(code, cookie);
}
static void f_unwind(void *fw, uint32_t cookie, int call)
{
    (void)fw;
    hk_unwind(cookie, call);
}
static int32_t f_route(uint32_t cookie, uint32_t code, uint32_t flags)
{
    return ui_views_route(pool, cookie, code, flags);
}

static uint32_t f_enter(void *fw, uintptr_t owner)
{
    (void)fw;
    return ui_owner_enter(owner);
}
static void f_leave(void *fw, uint32_t token)
{
    (void)fw;
    ui_owner_leave(token);
}

static void f_invalidate(void *fw, uint32_t view)
{
    (void)fw;
    (void)view;
    invalidates++;
}

static void d_draw(void *arg, const dk_canvas *c)
{
    draws[(intptr_t)arg]++;
    seen[2][(intptr_t)arg] = rt_source();
    last_canvas_w = c->width;
    tr(T_DRAW, (uint32_t)(intptr_t)arg);
    sc_run(SC_DRAW, (int)(intptr_t)arg);
}
static void d_tick(void *arg)
{
    int t = (int)(intptr_t)arg;
    ticks[t]++;
    tick_source[t] = rt_source();
}

/* The one input callback of a view of the harness. A key event is what the old `key` callback saw (counted in `keys`, answered with `key_result`, and it may open or close a view by `key_mode`); an encoder
   turn is counted in `inputs` only. Every event is kept in `last_input`. */
static int32_t d_input(void *arg, const dk_input_event *e)
{
    int t = (int)(intptr_t)arg;
    inputs[t]++;
    last_input[t] = *e;
    if (e->kind != DK_INPUT_KEY) {
        seen[1][t] = rt_source();
        tr(T_INPUT, (uint32_t)t);
        sc_run(SC_INPUT, t);
        return input_result;
    }
    keys[t]++;
    seen[0][t] = rt_source();
    last_key[t] = e->control;
    last_flags[t] = e->flags;
    tr(T_KEY, (uint32_t)t);
    if (key_mode == 3) {
        dk_ui_view_desc nd = mk(0, 5, 0, 1);
        opened_handle = pool_open(1, &nd);
        ui_views_close(pool, self_handle);
    }
    if (e->flags & DK_INPUT_FLAG_DOWN) {
        if (key_mode == 1) {
            dk_ui_view_desc nd = mk(0, 5, 0, 1);
            opened_handle = pool_open(1, &nd);
        } else if (key_mode == 2) {
            ui_views_close(pool, self_handle);
        }
    }
    sc_run(SC_KEY, t);
    return key_result;
}
static dk_ui_view_desc reopen_desc;
static void d_closed(void *arg)
{
    int t = (int)(intptr_t)arg;
    closed[t]++;
    seen[3][t] = rt_source();
    tr(T_CLOSED, (uint32_t)t);
    if (t == reopen_tag)
        reopened = pool_open(1, &reopen_desc);
    sc_run(SC_CLOSED, t);
}

static void sc_result(uintptr_t r)
{
    if (sc_res_n < 16)
        sc_res[sc_res_n++] = r;
}
static void sc_run(int kind, int tag)
{
    for (int i = 0; i < SC_STEPS; i++) {
        const sc_step *s = &script[kind][tag][i];
        dk_canvas c = {128, 64, 0, 0, 0, 0, 0};
        if (s->op == OP_END)
            break;
        switch (s->op) {
        case OP_OPEN: {
            dk_ui_view_desc nd = mk(s->flags, s->tag, 1, 1);
            sc_result(pool_open(s->a, &nd));
            break;
        }
        case OP_CLOSE:
            ui_views_close(pool, s->a);
            break;
        case OP_CLOSE_OWNER:
            sc_result(ui_views_close_owner(pool, s->a));
            break;
        case OP_FAIL_PUSH:
            push_fails = (int)s->a;
            break;
        case OP_FW_DRAW:
            ui_views_draw(pool, (uint32_t)s->a, &c);
            break;
        case OP_FW_KEY:
            sc_result((uintptr_t)ui_views_key(pool, (uint32_t)s->a, 29, s->flags));
            break;
        case OP_FW_ENCODER:
            sc_result((uintptr_t)ui_views_encoder(pool, (uint32_t)s->a, 0, 1, 0));
            break;
        case OP_FW_GONE:
            ui_views_gone(pool, (uint32_t)s->a);
            break;
        }
    }
}

void vw_reset(void)
{
    memset(draws, 0, sizeof draws);
    memset(keys, 0, sizeof keys);
    memset(closed, 0, sizeof closed);
    memset(seen, 0, sizeof seen);
    key_result = 0;
    input_result = 0;
    memset(inputs, 0, sizeof inputs);
    memset(ticks, 0, sizeof ticks);
    memset(tick_source, 0, sizeof tick_source);
    ids_next = 0;
    last_status = 0;
    memset(last_input, 0, sizeof last_input);
    pushes = closes = invalidates = push_fails = poll_fails = poll_starts = 0;
    pushed_overlay = 0;
    close_n = 0;
    reopen_tag = -1;
    reopened = 0;
    fake.fw = 0;
    fake.poll_start = f_poll_start;
    fake.push = f_push;
    fake.close = f_close;
    fake.invalidate = f_invalidate;
    fake.emit = f_emit;
    fake.key_new_down = f_new_down;
    fake.key_claim = f_claim;
    fake.key_unwind = f_unwind;
    fake.key_down = f_key_down;
    fake.enter = f_enter;
    fake.leave = f_leave;
    fake.top_view = f_top_view;
    fw_top = 0;
    hk_reset(f_route);
    ev_n = 0;
    trace_n = 0;
    sc_res_n = 0;
    memset(script, 0, sizeof script);
    memset(slot_handle, 0, sizeof slot_handle);
    pool = dkui_views_pool();
    memset(&defer, 0, sizeof defer);
    defer.start = defer_start;
    defer_starts = key_is_down = key_mode = 0;
    self_handle = opened_handle = 0;
    ui_views_init(pool, &fake, &defer);
}

/* with_key: the desc has a key function; with_closed: a closed function. tag identifies the view in the counters. */
uintptr_t vw_open(uintptr_t owner, uint32_t flags, int tag, int with_key, int with_closed)
{
    dk_ui_view_desc d = mk(flags, tag, with_key, with_closed);
    return pool_open(owner, &d);
}
uintptr_t vw_open_no_draw(void)
{
    dk_ui_view_desc d = mk(0, 0, 0, 0);
    d.draw = 0;
    return pool_open(1, &d);
}
/* The view `tag` with the named identity `id_n` (the same number is the same `id`), of any owner. */
uintptr_t vw_open_id(uintptr_t owner, uint32_t flags, int tag, int id_n)
{
    dk_ui_view_desc d = mk(flags, tag, 1, 1);
    d.id = id_named(id_n);
    return pool_open(owner, &d);
}
/* As vw_open_id, but a toggle: the handle of the view it opened, 0 when it closed one or was refused. */
uintptr_t vw_toggle(uintptr_t owner, int tag, int id_n)
{
    dk_ui_view_desc d = mk(0, tag, 1, 1);
    uintptr_t h = 0;
    d.id = id_named(id_n);
    last_status = ui_views_toggle(pool, owner, &d, &h);
    if (h)
        slot_handle[(h & 0xff) - 1] = h;
    return h;
}
/* The status that the last open or toggle gave (0 when it was accepted). */
int32_t vw_status(void)
{
    return last_status;
}
/* A view with no id. */
uintptr_t vw_open_no_id(void)
{
    dk_ui_view_desc d = mk(0, 0, 1, 1);
    d.id = 0;
    return pool_open(1, &d);
}
/* A view of the tag `tag` with a `tick` every `ms` milliseconds (0: refused). */
uintptr_t vw_open_tick(uintptr_t owner, int tag, uint32_t ms)
{
    dk_ui_view_desc d = mk(0, tag, 1, 1);
    d.tick = d_tick;
    d.tick_ms = ms;
    return pool_open(owner, &d);
}
/* A view whose desc says `size` (the size of the desc, plus `delta`) */
/* Opens with `size` = `delta` from the end of the last field of version 1 (`tick_ms`), or from sizeof the desc when `from_struct` is set. */
uintptr_t vw_open_size(int from_struct, int delta)
{
    dk_ui_view_desc d = mk(0, 0, 1, 1);
    int base =
        from_struct ? (int)sizeof d : (int)(offsetof(dk_ui_view_desc, tick_ms) + sizeof d.tick_ms);
    d.size = (uint32_t)(base + delta);
    return pool_open(1, &d);
}
/* The ticks that view `tag` has had, and the running source of the last one. */
int vw_ticks(int tag)
{
    return ticks[tag];
}
uint32_t vw_tick_source(int tag)
{
    return tick_source[tag];
}

uintptr_t vw_open_null(void)
{
    return pool_open(1, 0);
}
void vw_set_closed_reopens(int tag, int reopen_with_tag)
{
    reopen_tag = tag;
    reopen_desc = mk(0, reopen_with_tag, 0, 1);
}
uintptr_t vw_reopened(void)
{
    return reopened;
}
int vw_is_overlay(uint32_t slot)
{
    return ui_views_is_overlay(pool, slot);
}
void vw_close(uintptr_t h)
{
    ui_views_close(pool, h);
}
uint32_t vw_close_owner(uintptr_t owner)
{
    return ui_views_close_owner(pool, owner);
}
void vw_gone(uint32_t slot)
{
    ui_views_gone(pool, slot);
}
void vw_draw(uint32_t slot)
{
    dk_canvas c = {128, 64, 0, 0, 0, 0, 0};
    ui_views_draw(pool, slot, &c);
}
int vw_key(uint32_t slot, uint32_t code, uint32_t flags)
{
    return ui_views_key(pool, slot, code, flags);
}
int vw_encoder(uint32_t slot, uint32_t encoder, int32_t delta, uint32_t coarse)
{
    return ui_views_encoder(pool, slot, encoder, delta, coarse);
}
/* what input callback of view `tag` saw: 0 the number of calls, then kind, control, flags, delta, coarse of the last event */
int32_t vw_input(int tag, int field)
{
    const dk_input_event *e = &last_input[tag];
    switch (field) {
    case 0:
        return inputs[tag];
    case 1:
        return (int32_t)e->kind;
    case 2:
        return (int32_t)e->control;
    case 3:
        return (int32_t)e->flags;
    case 4:
        return e->delta;
    default:
        return (int32_t)e->coarse;
    }
}
/* One key event of the panel as the owner walks it, with the view of `slot` as the only module view on the stack: core/input decides first (a claimed key goes to its receiver), the stock walker then
   offers a new down to the view. Returns 1 when the event is consumed or taken by the view. */
int vw_walk(uint32_t slot, uint32_t code, uint32_t flags)
{
    if (hk_dispatch(code, flags))
        return 1;
    return ui_views_key(pool, slot, code, flags);
}
/* The capture table: the receiver of `code`. */
uint32_t vw_receiver(uint32_t code)
{
    return hk_receiver(code);
}
/* One UI pass at the reading `now` of a clock of `per_s` units a second. */
void vw_poll(uint32_t now, uint32_t per_s)
{
    ui_views_poll(pool, now, per_s);
}
void vw_set_key_result(int r)
{
    key_result = r;
}
/* the key callback of a full-screen view: mode 1 opens a view, mode 2 closes `self_handle` */
void vw_set_key_mode(int mode)
{
    key_mode = mode;
}
void vw_set_self(uintptr_t h)
{
    self_handle = h;
}
uintptr_t vw_opened(void)
{
    return opened_handle;
}
static int is_down(void *k, uint32_t code)
{
    (void)k;
    (void)code;
    return key_is_down;
}
void vw_set_key_down(int on)
{
    key_is_down = on;
}
void vw_defer_poll(void)
{
    ui_defer_poll(&defer, is_down, 0);
}
uint32_t vw_defer_pending(void)
{
    return ui_defer_pending(&defer);
}
void vw_fail_poll(int on)
{
    poll_fails = on;
}
int vw_poll_starts(void)
{
    return poll_starts;
}
void vw_fail_push(int on)
{
    push_fails = on;
}
uint32_t vw_used(void)
{
    return ui_views_used(pool);
}
int vw_ready(void)
{
    return ui_views_ready(pool);
}
/* A second `ui_views_init` of the same pool, over the same tables. */
void vw_reinit(void)
{
    ui_views_init(pool, &fake, &defer);
}
int vw_count(int what, int tag)
{
    switch (what) {
    case 0:
        return draws[tag];
    case 1:
        return keys[tag];
    case 2:
        return closed[tag];
    case 3:
        return pushes;
    case 4:
        return closes;
    case 5:
        return invalidates;
    default:
        return (int)last_key[tag];
    }
}
uint32_t vw_last_flags(int tag)
{
    return last_flags[tag];
}
uint32_t vw_pushed_overlay(void)
{
    return pushed_overlay;
}
uint32_t vw_closed_view(int i)
{
    return close_log[i];
}
int vw_events(void)
{
    return ev_n;
}
uint32_t vw_event(int i, int field)
{
    return ev[i][field];
}
uint32_t vw_canvas_width(void)
{
    return last_canvas_w;
}

/* A cookie that a view of `slot` would give now, and a route call that core/input could make with it. */
uint32_t vw_cookie(uint32_t slot)
{
    return dkui_view_cookie(slot, slot < DK_UI_VIEWS ? slot_handle[slot] : 0);
}
int vw_route(uint32_t cookie, uint32_t code, uint32_t flags)
{
    return ui_views_route(pool, cookie, code, flags);
}
uint32_t vw_counter(int which)
{
    return hk_counter((size_t)which);
}

/* Step `step` of the script of the callback `kind` of view `tag` (of the push of slot `tag` for SC_PUSH); the steps of a script end at the first op 0. */
void vw_script(int kind, int tag, int step, int op, uintptr_t a, int new_tag, uint32_t flags)
{
    script[kind][tag][step] = (sc_step){op, a, new_tag, flags};
}
int vw_script_results(void)
{
    return sc_res_n;
}
uintptr_t vw_script_result(int i)
{
    return sc_res[i];
}
/* The order of what ran since the last clear: see the T_ kinds. */
void vw_trace_clear(void)
{
    trace_n = 0;
    sc_res_n = 0;
}
int vw_trace_len(void)
{
    return trace_n;
}
uint32_t vw_trace(int i)
{
    return trace[i];
}
/* `n` actions of the key code 99 wait in the defer queue (what other users of it, as the text input, may hold) */
void vw_defer_fill(int n)
{
    ui_defer_enter(&defer, 99);
    for (int i = 0; i < n; i++)
        ui_defer_add(&defer, 0, defer_noop, 0, 0);
    ui_defer_leave(&defer);
}

/* ---- the hand-off of the stuck TRK (docs/plans/shortcuts.md 8.1): the real core/input walk (hk_walk) and the real pool; stock firmware is a model ----
   TRK (a key without a logical name) is held; PAGE completes a binding in a subscriber (the shortcuts service), which opens a full-screen page whose key callback uses every key
   and closes the page on a press (key mode 2). The model of the stock TrackSelectionView enters on the TRK press and leaves on the TRK release. PLAY with it open is the stock preset-clear dialog. */
#define HO_TRK 60u
#define HO_PAGE 61u
#define HO_PLAY 62u
static int ho_trk_held, ho_want_page, ho_tsv, ho_dialog, ho_page_open, ho_closes_seen;
static uintptr_t ho_page;

static uint32_t ho_sub(void *vc, const void *ev)
{
    const uint32_t *w = ev;
    uint32_t code = w[3], flags = w[4];
    (void)vc;
    if (code == HO_TRK)
        ho_trk_held = (flags & 1) != 0;
    if (code == HO_PAGE && (flags & 1) && ho_trk_held) {
        ho_want_page = 1;
        return 1;
    }
    return 0;
}

void vw_ho_start(void)
{
    vw_reset();
    ho_trk_held = ho_want_page = ho_tsv = ho_dialog = ho_page_open = ho_closes_seen = 0;
    ho_page = 0;
    hk_unsubscribe(ho_sub);
    hk_subscribe(ho_sub);
}
void vw_ho_end(void)
{
    hk_unsubscribe(ho_sub);
}

/* One key event of the panel: the walk of core/input, then the stock walker (the page first, as the top view; then the stock views), then the UI pass. */
void vw_ho_event(uint32_t code, uint32_t flags)
{
    uint32_t ev[5] = {0, 0, 0, code, flags};
    if (!hk_walk(0, ev)) {
        int taken =
            ho_page_open && ui_views_key(pool, (uint32_t)((ho_page & 0xff) - 1), code, flags);
        if (!taken) {
            if (code == HO_TRK)
                ho_tsv = (flags & 1) != 0;
            if (code == HO_PLAY && (flags & 1) && ho_tsv)
                ho_dialog = 1;
        }
    }
    /* the UI pass: the shortcut's `on` opens the page; the deferred close runs; the firmware sweeps a view that was asked to close */
    if (ho_want_page) {
        ho_want_page = 0;
        dk_ui_view_desc d = mk(0, 0, 1, 1);
        ho_page = pool_open(1, &d);
        ho_page_open = ho_page != 0;
        self_handle = ho_page; /* the page closes itself on a press */
        key_mode = 2;
        key_result = 1;
    }
    ui_defer_poll(&defer, is_down, 0);
    if (closes > ho_closes_seen) {
        ho_closes_seen = closes;
        ui_views_gone(pool, (uint32_t)((ho_page & 0xff) - 1));
        ho_page_open = 0;
    }
}
int vw_ho_state(int what)
{
    return what == 0 ? ho_tsv : what == 1 ? ho_dialog : ho_page_open;
}

/* The running source inside the last callback of `kind` (0 key, 1 input, 2 draw, 3 closed) of view `tag`. */
uint32_t vw_seen(int kind, int tag)
{
    return seen[kind][tag];
}

/* ---- the module page on top, and the chords of a view ---- */

/* The view the fake firmware has on top of its stack: what `push` gave for `slot` (0x1000 + slot), or another word for a stock view, or 0 for an empty stack. */
void vw_set_fw_top(uint32_t view)
{
    fw_top = view;
}

/* Two lists of chords the harness hands to views (static, as a module's are): list 1 has two chords, list 2 has one. */
static const dk_chord list1[2] = {{DK_INPUT_KEY, DK_KEY_YES, 0, 1, 0},
                                  {DK_INPUT_KEY, DK_KEY_TRIG1, 1, 1, 2}};
static const dk_chord list2[1] = {{DK_INPUT_KEY, DK_KEY_NO, 0, 1, 0}};
/* A list of 65 chords (one more than a view may have): zero entries, never read. */
static dk_chord too_long[65];
static const uint8_t odd_bytes[24] = {0};

/* Gives view `h` the list `which` (1 or 2; 0 an empty list; 3 NULL; 4 an odd pointer; 5 a list that is too long) with `count` entries (ignored for 1, 2 and 0), and `modal`: the status. */
int32_t vw_set_chords(uintptr_t h, int which, uint32_t count, uint32_t modal)
{
    switch (which) {
    case 1:
        return ui_views_set_chords(pool, h, list1, 2, modal);
    case 2:
        return ui_views_set_chords(pool, h, list2, 1, modal);
    case 3:
        return ui_views_set_chords(pool, h, 0, count, modal);
    case 4:
        return ui_views_set_chords(pool, h, odd_bytes + 1, count, modal);
    case 5:
        return ui_views_set_chords(pool, h, too_long, 65, modal);
    default:
        return ui_views_set_chords(pool, h, 0, 0, modal);
    }
}

static ui_top_page page;
/* 1 when a module page is on top (the answer is then read with vw_page). */
int vw_top_page(void)
{
    return ui_views_top_page(pool, &page);
}
/* The answer: 0 the owner, 1 the hash of the id, 2 the count of chords, 3 the modal flag, 4 which list (0 none, 1 or 2 the harness's, 3 another). */
uint32_t vw_page(int field)
{
    switch (field) {
    case 0:
        return (uint32_t)page.owner;
    case 1:
        return page.id;
    case 2:
        return page.chord_count;
    case 3:
        return page.modal;
    default:
        return page.chords == 0 ? 0 : page.chords == list1 ? 1 : page.chords == list2 ? 2 : 3;
    }
}
