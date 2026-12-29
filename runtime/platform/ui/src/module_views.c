/* Module views: a module view is the stock View (the generated struct) and one word of ours behind it: its pool slot. view_pool.h holds no firmware; `g_view_fw` is its firmware side
   (push, close, invalidate), built as the dialogs are: a make_shared block, View::ctor, a copy of the View vtable with slot 2 (key) and 4 (draw) replaced. */
#include <stddef.h>
#include <dk/core/status.h>
#include <dk/platform/ui.h>
#include <dk/shared/imports.h>
#include <dk/shared/log_kinds.h>
#include "dk_fw_view.h"
#include "dkrt.h"
#include "canvas_fw.h"
#include "fw_block.h"
#include "fw_operands.h"
#include "fw_view.h"
#include "key_input.h"
#include "module_views.h"
#include "open_refused.h"
#include "owner_call.h"
#include "owner_unload.h"
#include "probe_led_claim.h"
#include "defer_queue.h"
#include "poll.h"
#include "refusals.h"
#include "screen_event.h"
#include "std_fn.h"
#include "view_detach.h"
#include "view_pool.h"

/* -- views -- */
/* A module view is the stock View (the generated struct, size 0x4c: the rule cf.view.struct.View) and one word of ours behind it: its pool slot. */
#define VIEW_SLOT_AT sizeof(View)
#define VIEW_ENCODER_AT 4 /* the EncoderHandler sub-object: its vptr is at View + 4 */
#define VIEW_LED_AT (VIEW_SLOT_AT + sizeof(uint32_t)) /* PROBE: the LedHandler part */
#define VIEW_OBJ_SIZE (VIEW_LED_AT + PROBE_LED_PART_BYTES)

/* Slot 4 of the view vtable: draw(this, Bitmap *). */
static void mv_draw(uint8_t *view, uint8_t *bitmap)
{
    ui_canvas_fw fw;
    ui_canvas c;
    ui_canvas_fw_for(&fw, bitmap);
    uint32_t slot = read_u32(view + VIEW_SLOT_AT);
    ui_canvas_bind(&c, &fw);
    /* a full-screen page starts from a clear canvas; an overlay draws over the stock screen */
    if (!ui_views_is_overlay(ui_views_pool(), slot))
        ui_canvas_clear(&c);
    ui_views_draw(ui_views_pool(), slot, &c.canvas);
}

/* Slot 2 of the view vtable: key(this, KeyEvent *): code at +0xc, flags at +0x10. Returns nonzero when the key is used. */
static uint32_t mv_key(uint8_t *view, uint8_t *ev)
{
    return (uint32_t)ui_views_key(ui_views_pool(), read_u32(view + VIEW_SLOT_AT),
                                  read_u32(ev + 0xc), read_u32(ev + 0x10));
}

/* Slot 2 of the encoder sub-object's vtable (the View's second base, EncoderHandler, at +4): handle(this = view + 4, EncoderEvent *): the 1-based encoder at +0xc,
   the detents at +0x10, the coarse byte at +0x14 (findings 155 and 188). The walker offers the event to each view from the top until one returns nonzero. */
static uint32_t mv_encoder(uint8_t *sub, uint8_t *ev)
{
    return (uint32_t)ui_views_encoder(
        ui_views_pool(), read_u32(sub - VIEW_ENCODER_AT + VIEW_SLOT_AT), read_u32(ev + 0xc) - 1,
        (int32_t)read_u32(ev + 0x10), ev[0x14] != 0);
}

/* core/input's route function: an event of a key that a module view took, whatever view is on top. */
static int32_t mv_route(uint32_t cookie, uint32_t code, uint32_t flags)
{
    return ui_views_route(ui_views_pool(), cookie, code, flags);
}

/* The detach callback of the firmware view (registered through slot 16): the view left the stack. */
static void mv_detached(uint32_t slot)
{
    ui_views_gone(ui_views_pool(), slot);
}

/* Our own vtable: the View vtable (the vptr the constructor stored) copied, slot 2 (key) and 4 (draw) replaced. Slot 0 stays View's complete
   destructor and slot 1 its deleting one. One copy serves every module view. */
static uint32_t g_view_vt[VT_WORDS];

static void own_view_vtable(uint8_t *obj)
{
    uint32_t *old = (uint32_t *)vtable(obj);
    if (!g_view_vt[2]) {
        for (int i = 0; i < VT_WORDS; i++)
            g_view_vt[i] = old[i - 2];
        g_view_vt[2 + VT_PAINT] = (uint32_t)mv_draw;
        g_view_vt[2 + VT_KEY] = (uint32_t)mv_key;
    }
    *(uint32_t **)obj = &g_view_vt[2];
}

/* The encoder sub-object's vtable (the stock EncoderHandler's: offset_to_top, typeinfo and slots 0 to 2, which the View constructor stored at +4) copied, slot 2 (the
   encoder handler, stock: not used) replaced. One copy serves every module view. */
static uint32_t g_enc_vt[ENC_VT_WORDS];

static void own_encoder_vtable(uint8_t *obj)
{
    uint32_t *old = *(uint32_t **)(obj + VIEW_ENCODER_AT);
    if (!g_enc_vt[2]) {
        for (int i = 0; i < ENC_VT_WORDS; i++)
            g_enc_vt[i] = old[i - 2];
        g_enc_vt[2 + VT_ENCODER] = (uint32_t)mv_encoder;
    }
    *(uint32_t **)(obj + VIEW_ENCODER_AT) = &g_enc_vt[2];
}

/* Make the firmware view for pool slot `slot` and push it, as the dialogs are: a make_shared block (0x10 control block, the object at +0x10, the
   control-block vtable of the stock ConfirmWindow, whose dispose calls slot 0 of the object and whose destroy frees the block), pushed on the view
   manager; our own count is released afterwards, so the firmware frees the view after its sweep. Opaque: a full-screen view hides the views below, an
   overlay does not. Returns the object as the opaque word, 0 when it could not be made. */
static uint32_t fwv_push(void *fw, uint32_t slot, int overlay)
{
    (void)fw;
    if (!fw_screens())
        return 0;
    uint8_t *blk = ui_new_block(VIEW_OBJ_SIZE, &fw_confirm_cb_vt);
    if (!blk)
        return 0;
    uint8_t *obj = blk + 0x10;
    dk_fw_view_view_ctor(obj, "dkview"); /* the name is kept by pointer: static */
    own_view_vtable(obj);
    own_encoder_vtable(obj);
    probe_led_claim_attach(obj, VIEW_LED_AT, g_view_vt, g_enc_vt); /* PROBE */
    *(uint32_t *)(obj + VIEW_SLOT_AT) = slot;
    ((View *)obj)->opaque = overlay ? 0 : 1; /* before the push: the push runs the relayout */
    ui_view_on_detach(obj, slot, mv_detached);
    return ui_push_shared(blk) ? (uint32_t)obj : 0;
}

/* Flag the view for removal: slot 10 (close). [D] only flags; the sweep removes it. */
static void fwv_close(void *fw, uint32_t view)
{
    (void)fw;
    uint8_t *v = (uint8_t *)view;
    ((void (*)(uint8_t *))vtable(v)[VT_CLOSE])(v);
}

static void fwv_invalidate(void *fw, uint32_t view)
{
    (void)fw;
    dk_fw_view_invalidate((uint8_t *)view);
}

static int32_t fwv_poll_start(void *fw)
{
    (void)fw;
    return ui_poll_start();
}

static void fwv_emit(void *fw, uint32_t kind, uint32_t flags, uintptr_t owner, uint32_t a,
                     uint32_t b)
{
    (void)fw;
    emit_event(kind, flags, owner, a, b);
}

static uint32_t fwv_enter(void *fw, uintptr_t owner)
{
    (void)fw;
    return ui_owner_enter(owner);
}

static void fwv_leave(void *fw, uint32_t token)
{
    (void)fw;
    ui_owner_leave(token);
}

/* The view on top of the firmware's view stack: the one walk, `ui_fw_top_view` of the Rust object (src/rs/src/fw_stack.rs), which the runtime's debug read shares. */
uint32_t ui_fw_top_view(uint32_t ddr_base, uint32_t ddr_bytes);

extern const DkrtDevice dkrt_dev;

static uint32_t fwv_top_view(void *fw)
{
    (void)fw;
    return ui_fw_top_view(dkrt_dev.ddr_cached_base, dkrt_dev.ddr_bytes);
}

static const ui_view_fw g_view_fw = {
    0,         fwv_poll_start,     fwv_push,        fwv_close,        fwv_invalidate,
    fwv_emit,  key_input_new_down, key_input_claim, key_input_unwind, key_input_down,
    fwv_enter, fwv_leave,          fwv_top_view};

/* The pool, started by the first open or toggle of any module. */
static ui_views *ready_pool(void)
{
    if (!ui_views_ready(ui_views_pool())) {
        ui_views_init(ui_views_pool(), &g_view_fw, ui_defer_queue_get());
        key_input_start(mv_route);
    }
    return ui_views_pool();
}

/* A refusal is told once per module with the status the pool gave (DK_E_BUSY for a full pool, DK_E_CONTRACT for a wrong desc). */
static dk_ui_view *told(dk_ui *ui, int32_t status, uintptr_t handle)
{
    if (status)
        ui_open_refused(owner_of(ui), UI_OPEN_VIEW, status);
    return (dk_ui_view *)handle;
}

dk_ui_view *dk_ui_view_open(dk_ui *ui, const dk_ui_view_desc *d)
{
    uintptr_t handle;
    int32_t status = ui_views_open(ready_pool(), owner_of(ui), d, &handle);
    return told(ui, status, handle);
}

dk_ui_view *dk_ui_view_toggle(dk_ui *ui, const dk_ui_view_desc *d)
{
    uintptr_t handle;
    int32_t status = ui_views_toggle(ready_pool(), owner_of(ui), d, &handle);
    return told(ui, status, handle);
}

int32_t dk_ui_view_set_chords(dk_ui_view *v, const dk_chord *chords, uint32_t count, uint32_t modal)
{
    ui_views *pool = ui_views_pool();
    uintptr_t handle = (uintptr_t)v;
    int32_t status = ui_views_set_chords(pool, handle, chords, count, modal);
    if (status) {
        /* a handle that names no view has no owner: those refusals share one key, still told once */
        uintptr_t owner = ui_views_owner(pool, handle);
        ui_open_refused(owner ? owner : UI_REFUSED_UNKNOWN_OWNER, UI_OPEN_CHORDS, status);
    }
    return status;
}

void dk_ui_view_close(dk_ui_view *v)
{
    if (ui_views_ready(ui_views_pool()))
        ui_views_close(ui_views_pool(), (uintptr_t)v);
}

void ui_module_views_poll(uint32_t now, uint32_t per_s)
{
    if (ui_views_ready(ui_views_pool()))
        ui_views_poll(ui_views_pool(), now, per_s);
}

uint32_t ui_module_views_used(void)
{
    return ui_views_used(ui_views_pool());
}

void ui_module_views_drop_owner(uintptr_t owner)
{
    ui_views_close_owner(ui_views_pool(), owner);
}
