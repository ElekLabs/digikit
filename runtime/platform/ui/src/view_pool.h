/* The pool of module screens (dk_ui_view_open of <dk/platform/ui.h>): one owner object for the state of every open view and for the rules of its
   life. It holds no firmware: everything that touches a firmware View goes through `ui_view_fw`, which module_views.c implements and the host test fakes
   (runtime/platform/ui/host/tests/views.rs).

   Life of a slot: FREE, then OPEN (the firmware view is on the stack; OPENING first when a key callback opened it: the push waits for the key release, see
   key_defer.h), then CLOSING (a close was asked, the firmware has not removed the view yet: it only
   flags it and a sweep removes it later), then FREE again when the firmware reports the view gone (`ui_views_gone`). A slot is not reused before that,
   because the firmware may still call draw or key of the view until the sweep.
   A handle is the slot number plus a count that changes at every reuse, so a handle that is closed already, or one that a unload closed, does nothing.
   The firmware calls `ui_views_draw`, `ui_views_key` and `ui_views_gone` with the slot number it was given at `push`. */
#ifndef DK_UI_VIEW_POOL_H
#define DK_UI_VIEW_POOL_H
#include <stdint.h>
#include <dk/platform/ui.h>
#include <dk/shared/keys.h>
#include <dk/shared/log_kinds.h>
#include "key_defer.h"

/* What the pool asks of the firmware. `fw` is passed back to each call. */
typedef struct ui_view_fw {
    void *fw;
    /* Called before anything is taken for a new view: make sure the per-pass poll runs (ui_views_poll is called from it). 0, or a negative code: the view is then
       not opened, so `closed` of its desc never runs for a view the caller did not get. */
    int32_t (*poll_start)(void *fw);
    /* Make the firmware view for slot `slot` (it calls ui_views_draw, ui_views_key and ui_views_gone with it), push it on the view stack and give
       back our own reference to it. Returns the view as an opaque word, or 0 when it could not be made. `overlay`: not opaque, keys pass on. */
    uint32_t (*push)(void *fw, uint32_t slot, int overlay);
    /* Flag the view for removal; the firmware reports it with ui_views_gone later. */
    void (*close)(void *fw, uint32_t view);
    /* Ask for a redraw of the view. */
    void (*invalidate)(void *fw, uint32_t view);
    /* A log event (`DK_LOG_VIEW_OPENED` or `DK_LOG_VIEW_CLOSED` of <dk/shared/log_kinds.h>) with its flags (always `DK_LOG_F_KEEP`), the owner handle and two words. */
    void (*emit)(void *fw, uint32_t kind, uint32_t flags, uintptr_t owner, uint32_t a, uint32_t b);
    /* The key capture of core/input (docs/plans/shortcuts.md 8.5), which routes every key event to the receiver of its press. `key_new_down`: is the event being walked, `code`/`flags`, a press that
       nobody has taken? A view uses only those. `key_claim`: the view with `cookie` took the new down `code` (valid during that walk only). `key_unwind`: the view of `cookie` lost its keys: with
       `call` core/input delivers a synthetic up of each to ui_views_route, without it only forgets them. */
    int32_t (*key_new_down)(void *fw, uint32_t code, uint32_t flags);
    void (*key_claim)(void *fw, uint32_t code, uint32_t cookie);
    void (*key_unwind)(void *fw, uint32_t cookie, int call);
    /* Is the logical key `key` (<dk/shared/keys.h>) physically down now? A question to core/input's capture table, which sees every key event; the pool asks it for FUNC when an encoder turn
       comes, because the firmware's encoder event has no FUNC bit. 0 for a key the device has not, or when core/input has no table (logged once, `KEY_CAPTURE_ABSENT`). */
    int32_t (*key_down)(void *fw, uint32_t key);
    /* Run the callbacks of a module as that module (owner_call.h): `enter` before each call of a view's draw, input, closed or tick, with the owner key of the view; it gives a token that `leave` takes after the
       call, which gives back what ran before, so calls nest. */
    uint32_t (*enter)(void *fw, uintptr_t owner);
    void (*leave)(void *fw, uint32_t token);
    /* The view on top of the firmware's view stack, as the word `push` gave for it; 0 when the stack is empty or cannot be read now (the pool then has no page on top). */
    uint32_t (*top_view)(void *fw);
} ui_view_fw;

/* The module page on top, as `ui_views_top_page` answers it (the Rust `TopPage`, words of pointer size). `id` is the hash of the desc's `id` text (`dkheader::name_hash`, the number an action's `scope` is
   named by); `chords` and `chord_count` the list its focused component gave (`dk_ui_view_set_chords`), `modal` 1 when no view or global shortcut may fire while the page is on top. `owner` is the module that opened the page: its record + 1 (`ModuleOwner` of dkrt-sdk); a view of a core module is never a top page. */
typedef struct ui_top_page {
    uintptr_t owner;
    uint32_t id;
    const void *chords;
    uint32_t chord_count;
    uint32_t modal;
} ui_top_page;

/* The pool's state is private to its owner, the Rust crate `dkrt-ui-views` (runtime/platform/ui/views), whose functions these are: a caller holds a `ui_views` and passes it to the calls below. A pool that was never
   initialised has no firmware table, and every call does nothing. */
typedef struct ui_views ui_views;

/* The one pool of the image (runtime/platform/ui/src/rs). */
ui_views *ui_views_pool(void);

void ui_views_init(ui_views *p, const ui_view_fw *fw, ui_defer *defer);

/* 1 when `ui_views_init` has given the pool its firmware table. */
int ui_views_ready(const ui_views *p);

/* Open a view for `owner`, or find the one the owner has open with the same `id` (one that is closing does not count). The desc is read as far as its `size` says: a `size` below the version 1 desc or above the one the runtime
   knows, no `id`, no draw, an unknown flag or a `tick` with no period is refused. In a key callback (a press) the view is opened when the key is released: the handle is valid at once (`closed` runs if the push then
   fails, or if the handle is closed before the push) and the slot is taken. Returns 0 and the handle (never 0) in `*handle`, or the status that refused it (DK_E_CONTRACT for a wrong desc, DK_E_BUSY when no slot is free, the code
   of the poll that could not start, DK_E_NOMEM when the firmware could not make the view), with `*handle` 0. */
int32_t ui_views_open(ui_views *p, uintptr_t owner, const dk_ui_view_desc *d, uintptr_t *handle);

/* Keep the chords of the view `handle` and its modal flag (`dk_ui_view_set_chords` of <dk/platform/ui.h>): the list is static module memory and the pool keeps the pointer; the next call replaces it and a closed view has none.
   Returns 0, or DK_E_NOT_FOUND for a handle that is no open view and DK_E_CONTRACT for a null list with a count, an odd pointer or more than 64 chords; the view keeps what it had. */
int32_t ui_views_set_chords(ui_views *p, uintptr_t handle, const void *chords, uint32_t count,
                            uint32_t modal);

/* PROBE: 1 and {owner, can, LED id, value} in `out` when the view of `slot` has a probe entry. */
int32_t ui_views_probe_led(const ui_views *p, uint32_t slot, uint32_t out[4]);

/* The owner of the view `handle`, 0 for a handle that is no live view. */
uintptr_t ui_views_owner(const ui_views *p, uintptr_t handle);

/* 1 and the answer in `*out` when a module page is on top of the firmware's view stack: an open view that its module can still be called for (it has an `input`), full screen, whose firmware view is the top of the stack. 0
   (and `*out` as it was) while the view is opening or closing, after its module unloaded, when a stock view or an overlay covers it, and when the stack cannot be read. */
int ui_views_top_page(const ui_views *p, ui_top_page *out);

/* Close the view the owner has open with the `id` of `d` (`*handle` is then 0), or open it as ui_views_open does. Returns 0 or the status that refused the open. */
int32_t ui_views_toggle(ui_views *p, uintptr_t owner, const dk_ui_view_desc *d, uintptr_t *handle);

/* Ask for the close of an open view; in a key callback (a press) it happens when the key is released. No effect on a handle that is closed or not valid. `closed` of the desc runs later, from ui_views_gone. */
void ui_views_close(ui_views *p, uintptr_t handle);

/* The owner unloads: close each of its views and call nothing of its desc any more (not draw, key or closed). Returns how many were closed. */
uint32_t ui_views_close_owner(ui_views *p, uintptr_t owner);

/* Firmware to pool. draw: the view is on screen this frame. */
void ui_views_draw(ui_views *p, uint32_t slot, const dk_canvas *c);

/* 1 when the view of `slot` is an overlay: core/ui clears the canvas of any other view before `draw`. */
int ui_views_is_overlay(const ui_views *p, uint32_t slot);

/* Firmware to pool: the stock walker offers the key event of the view. Only a new down (a press without the repeat flag, `key_new_down`) is taken or passed here: the ups and the repeats of a key go
   to the receiver of its press (core/input), so every other event gives 0. Returns 1 when the new down is used and must not go on to the views below, 0 when it passes on. An overlay
   passes every key on. A closing full-screen view takes every new down without a call. An open one gives a key with a name to the module (`input`); a key the module uses, or whose callback queued an
   action, is taken. Any other key follows the key default (views/src/key_default.rs): TRIG1 to TRIG16, the arrows, YES, the encoder pushes and LEVEL_PUSH are taken, NO closes the view at once and is taken, a parameter page key and SETTINGS
   close the view at once and pass on, every other key and a key without a name pass on. A key the module used is claimed for the view (`key_claim`): its up and repeats come back through ui_views_route. A key that is only stopped, or taken by a closing view, is claimed for nobody (a cookie that names no slot): its up and repeats are consumed with no call. A key that passes on
   is not claimed, so the stock views get its press and its release. */
int ui_views_key(ui_views *p, uint32_t slot, uint32_t code, uint32_t flags);

/* core/input to pool: an event of a key that the view `cookie` took, whatever view is on top (views/src/view_pool/route.rs). A cookie of a slot that is free or was reused is stale: the event is dropped with no
   call. Otherwise the module's `key` gets it (a release that an action of the press waits for is not given, as ui_defer_released says). Always 1: the event is consumed. A cookie that names no slot (a stopped key) is consumed with no call. The module's `input` gets `flags` as the firmware's bits of the event (bits 0 to 6 of `flags`, KeyFlags::event_bits), `key` the word as it is. */
int ui_views_route(ui_views *p, uint32_t cookie, uint32_t code, uint32_t flags);

/* Firmware to pool: an encoder turn (`encoder` 0 to 7; 8 is the level encoder, the firmware's encoder 9; the event it gives has no flag bit, `delta` detents, `coarse` the coarse flag). Returns 1 when the turn is used and must not go on to the views
   below: a full-screen view takes every turn (it calls the input callback when it has one, and a closing view takes it without a call); 0 for an overlay and for a view that waits for its push. */
int ui_views_encoder(ui_views *p, uint32_t slot, uint32_t encoder, int32_t delta, uint32_t coarse);

/* Firmware to pool: the view left the stack (views/src/view_pool/gone.rs). The keys the view still holds get a synthetic up while the slot is still its own; then the slot is free and `closed` of the desc runs
   (unless the owner is gone). */
void ui_views_gone(ui_views *p, uint32_t slot);

/* Once per UI pass while any view is open, with the clock reading `now` of the pass (`per_s` units make a second, as in tick.h): runs the `tick` of each open view that is due, as its owner, then asks the firmware
   to redraw each open view, as the firmware draws only after a request. */
void ui_views_poll(const ui_views *p, uint32_t now, uint32_t per_s);

/* Views that are OPEN or CLOSING. */
uint32_t ui_views_used(const ui_views *p);

/* The logical key for a panel code, or DK_KEY_NONE for a code that has no name. Defined in panel_keys.c (the host test has its own); the pool calls it. */
dk_key ui_key_of_code(uint32_t code);

/* The panel code of a logical key on this device (the key map itself, not its reverse), 0 when the device has no such key. */
uint32_t ui_code_of_key(dk_key key);

#endif
