/* Native mechanics ported from the preserved lab Sketch117 view. No Sketch
 * gesture, recorder state, selection or drawing policy belongs here. */
#include <dk/platform/tool_view.h>
#include <dk/core/status.h>
#include "dkrt.h"
#include "dk_fw_draw.h"
#include "dk_fw_input.h"
#include "dk_fw_mem.h"
#include "dk_fw_string.h"
#include "dk_fw_text.h"
#include "dk_fw_view.h"
#include "dk_fw_window.h"
#include "leds.h"
#if defined(__GNUC__) && !defined(__clang__)
#pragma GCC optimize("no-jump-tables", "no-tree-switch-conversion",                                \
                     "no-tree-loop-distribute-patterns")
#endif

struct dk_tool_view {
    dk_module_ctx *owner;
    const dk_tool_view_desc_v1 *desc;
    uint8_t *native;
    uint32_t delivered;
};
static struct dk_tool_view tool_view_client;
static int32_t view_owner_id = -1;
static uint32_t name_serial;
static dk_tool_name_fn *name_callback;
static void *name_arg;

static void view_owner_gone(uint32_t owner_id)
{
    if (view_owner_id != (int32_t)owner_id)
        return;
    tool_leds_release();
    uint8_t *native = tool_view_client.native;
    tool_view_client.owner = 0;
    tool_view_client.desc = 0;
    tool_view_client.native = 0;
    view_owner_id = -1;
    name_callback = 0;
    if (native)
        ((void (*)(uint8_t *))(*(uint32_t **)native)[10])(native);
}

static uint32_t primary[21], secondary[5], tables_ready;
static uint8_t *drawing;
extern int32_t tool_original_main_key(uint8_t *, const uint32_t *);
extern int32_t tool_original_view_route(uint8_t *, const uint32_t *);
extern const uint32_t tool_base_tables[] __asm__("cf.view.data.base_view_tables");
extern const uint32_t tool_label_lit __asm__("cf.view.site.font_label_lit");
extern const uint32_t tool_value_lit __asm__("cf.view.site.font_value_lit");
extern const uint32_t tool_choice_lit __asm__("cf.view.site.choice_config_lit");
extern const uint32_t tool_name_cb_lit __asm__("cf.view.site.name_cb_vtable_lit");

static int valid(dk_tool_view *v)
{
    return v == &tool_view_client && tool_view_client.owner;
}
static int active(void)
{
    if (!tool_view_client.native)
        return 0;
    uint8_t *controller = (uint8_t *)(uintptr_t)*(uint32_t *)(tool_view_client.native + 0x2c);
    if (!controller)
        return 0;
    uint8_t *sentinel = controller + 0x14;
    uint8_t *last = *(uint8_t **)(sentinel + 4);
    return last != sentinel && *(uint8_t **)(last + 8) == tool_view_client.native;
}
static void lights(dk_tool_view *v, uint32_t sample, uint32_t linked, uint32_t targets)
{
    if (!valid(v))
        return;
    if (!active() || dk_fw_input_key_down(50)) { /* native SAMPLING */
        tool_leds_release();
        return;
    }
    if ((linked || targets) &&
        (dk_fw_input_key_down(DK_TOOL_TRACK) || dk_fw_input_key_down(DK_TOOL_FUNCTION) ||
         dk_fw_input_key_down(DK_TOOL_RECORD) || dk_fw_input_key_down(23))) /* PTN */
        linked = targets = 0;
    tool_leds_update(sample, linked & 0xffffu, targets & 0xffffu);
}
static int32_t dispatch(uint32_t scope, const uint32_t *native)
{
    if (!tool_view_client.owner)
        return 0;
    uint32_t flags = native[4];
    dk_tool_event_v1 e = {DK_TOOL_KEY,
                          scope,
                          native[3],
                          (flags & 1u ? DK_TOOL_DOWN : 0) | (flags & 8u ? DK_TOOL_REPEAT : 0) |
                              (flags & 32u ? DK_TOOL_HOLD : 0),
                          dk_fw_input_key_down(17) ? DK_TOOL_FUNC : 0,
                          active(),
                          0};
    if (scope == DK_TOOL_MAIN || scope == DK_TOOL_FOCUSED)
        tool_view_client.delivered = 1;
    return tool_view_client.desc->event(tool_view_client.desc->arg, &e);
}
static void draw_text(int32_t x, int32_t y, uint32_t face, const char *text)
{
    if (!drawing || !text || face > DK_TOOL_VALUE)
        return;
    uint32_t font[2];
    dk_fw_text_font_construct(
        font, (const void *)(uintptr_t)(face == DK_TOOL_VALUE ? tool_value_lit : tool_label_lit));
    dk_fw_text_draw_fmt(drawing, (uint8_t *)font, x, y, 2, "%s", text);
    dk_fw_text_font_destruct(font);
}
static void draw_rect(int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t color)
{
    if (drawing)
        dk_fw_draw_fill_rect(drawing, x0, y0, x1, y1, color);
}
static void native_draw(uint8_t *view, uint8_t *bitmap)
{
    if (view != tool_view_client.native)
        return;
    dk_fw_draw_bitmap_clear(bitmap, 0, 1);
    static const dk_tool_canvas_v1 canvas = {128, 64, draw_text, draw_rect};
    drawing = bitmap;
    tool_view_client.desc->draw(tool_view_client.desc->arg, &canvas);
    drawing = 0;
}
static int32_t native_key(uint8_t *view, const uint32_t *event)
{
    return view == tool_view_client.native ? dispatch(DK_TOOL_FOCUSED, event) : 0;
}
static int32_t native_turn(uint8_t *view, const uint32_t *event)
{
    if (view != tool_view_client.native)
        return 0;
    for (uint32_t i = 0; i < 8; ++i) {
        if (!(dk_fw_input_encoder_active(event, i) & 255u))
            continue;
        int32_t delta = dk_fw_input_encoder_choice(view + 0x50, event,
                                                   (const void *)(uintptr_t)tool_choice_lit);
        if (delta > 1)
            delta = 1;
        if (delta < -1)
            delta = -1;
        if (delta) {
            dk_tool_event_v1 e = {DK_TOOL_ENCODER,
                                  DK_TOOL_FOCUSED,
                                  i,
                                  0,
                                  dk_fw_input_key_down(17) ? DK_TOOL_FUNC : 0,
                                  active(),
                                  delta};
            tool_view_client.desc->event(tool_view_client.desc->arg, &e);
        }
        return 1;
    }
    return 1;
}
static int32_t secondary_turn(uint8_t *view, const uint32_t *event)
{
    return native_turn(view - 4, event);
}
static void native_destroy(uint8_t *view)
{
    if (tool_view_client.native == view) {
        tool_leds_release();
        tool_view_client.native = 0;
        if (tool_view_client.desc->closed)
            tool_view_client.desc->closed(tool_view_client.desc->arg);
    }
    uint8_t *scaler = view + 0x50;
    ((void (*)(uint8_t *))(*(uint32_t **)scaler)[0])(scaler);
    dk_fw_view_dtor(view);
}
static void dispose(uint32_t *block)
{
    native_destroy((uint8_t *)(uintptr_t)block[3]);
}
static void free_block(uint8_t *block)
{
    dk_fw_mem_free(block);
}
static const uint32_t shared_table[5] = {0, 0, (uint32_t)dispose, (uint32_t)free_block, 0};
static void tables(void)
{
    if (tables_ready)
        return;
    for (uint32_t i = 0; i < 19; ++i)
        primary[i] = tool_base_tables[i];
    for (uint32_t i = 0; i < 5; ++i)
        secondary[i] = tool_base_tables[19 + i];
    primary[2] = (uint32_t)native_destroy;
    primary[4] = (uint32_t)native_key;
    primary[6] = (uint32_t)native_draw;
    primary[19] = (uint32_t)native_turn;
    primary[20] = (uint32_t)dk_fw_view_push_noop;
    secondary[4] = (uint32_t)secondary_turn;
    tables_ready = 1;
}

int32_t dk_tool_view_v1_open(dk_module_ctx *ctx, const void *descriptor, uint32_t size,
                             dk_tool_view **out)
{
    const dk_tool_view_desc_v1 *d = descriptor;
    const dk_tool_lit_view_v1 *lit = size == sizeof(*lit) ? descriptor : 0;
    if (!ctx || !out || !d || (size != sizeof(*d) && !lit) || (lit && !lit->writer) ||
        d->revision != DK_TOOL_VIEW_REVISION ||
        !d->name || !d->event || !d->draw)
        return DK_E_CONTRACT;
    if (tool_view_client.owner && (tool_view_client.owner != ctx || tool_view_client.desc != d))
        return DK_E_BUSY;
    int32_t id = dkrt_ctx_owner((uintptr_t)ctx);
    if (id < 0)
        return id;
    int32_t rc = dkrt_unload_observer_add((uintptr_t)view_owner_gone);
    if (rc < 0)
        return rc;
    view_owner_id = id;
    tool_view_client.owner = ctx;
    tool_view_client.desc = d;
    if (lit)
        *lit->writer = lights;
    *out = &tool_view_client;
    return 0;
}
int32_t dk_tool_view_v1_show(dk_tool_view *v)
{
    if (!valid(v))
        return DK_E_CONTRACT;
    if (v->native)
        return 0;
    tables();
    uint32_t *block = (uint32_t *)dk_fw_mem_new(0x160);
    if (!block)
        return DK_E_NOMEM;
    for (uint32_t i = 0; i < 0x160u / 4u; ++i)
        ((volatile uint32_t *)block)[i] = 0;
    uint8_t *view = (uint8_t *)(block + 4);
    block[0] = (uint32_t)shared_table;
    block[1] = block[2] = 1;
    block[3] = (uint32_t)view;
    dk_fw_view_ctor(view, v->desc->name);
    *(uint32_t *)view = (uint32_t)(primary + 2);
    *(uint32_t *)(view + 4) = (uint32_t)(secondary + 2);
    dk_fw_input_scaler_ctor(view + 0x50);
    v->native = view;
    shared_ptr sp = {(uint32_t)view, (uint32_t)block};
    uint8_t *manager = dk_fw_view_brain_view_manager(dk_fw_view_brain_instance());
    dk_fw_view_view_controller_push(manager, &sp, 0);
    dk_fw_string_shared_ptr_release(&sp.ctl);
    return 0;
}
void dk_tool_view_v1_close(dk_tool_view *v)
{
    if (valid(v) && v->native)
        ((void (*)(uint8_t *))(*(uint32_t **)v->native)[10])(v->native);
}
uint32_t dk_tool_view_v1_is_open(dk_tool_view *v)
{
    return valid(v) && v->native;
}
uint32_t dk_tool_view_v1_is_active(dk_tool_view *v)
{
    return valid(v) && active();
}
void dk_tool_view_v1_invalidate(dk_tool_view *v)
{
    if (valid(v) && v->native)
        dk_fw_view_invalidate(v->native);
}
static uint32_t name_manager(uint32_t *dest, const uint32_t *source, uint32_t op)
{
    if (op == 0)
        *dest = 0;
    else if (op == 1)
        *dest = (uint32_t)source;
    else if (op == 2) {
        dest[0] = source[0];
        dest[1] = source[1];
    }
    return 0;
}
static void name_done(const uint32_t *storage, const uint32_t *name)
{
    if (name_callback && storage[0] == name_serial) {
        dk_tool_name_fn *done = name_callback;
        name_callback = 0;
        done(name_arg, (const char *)(uintptr_t)*name);
    }
}
int32_t dk_tool_view_v1_name(dk_tool_view *v, const char *title, const char *initial,
                             uint32_t limit, dk_tool_name_fn *done, void *arg)
{
    if (!valid(v) || !title || !initial || !done || !limit || limit > 63)
        return DK_E_CONTRACT;
    if (!active())
        return DK_E_BUSY;
    uint32_t *block = (uint32_t *)dk_fw_mem_new(0xb0);
    if (!block)
        return DK_E_NOMEM;
    block[0] = tool_name_cb_lit;
    block[1] = block[2] = 1;
    block[3] = (uint32_t)(block + 4);
    uint8_t allocator = 0;
    uint32_t t, n;
    dk_fw_string_std_string_ctor(&t, title, &allocator);
    dk_fw_string_std_string_ctor(&n, initial, &allocator);
    name_callback = done;
    name_arg = arg;
    uint32_t callback[4] = {++name_serial, 0, (uint32_t)name_manager,
                            (uint32_t)name_done};
    dk_fw_window_tool_name_ctor(block + 4, &t, &n, 0, limit, 0, callback);
    dk_fw_string_std_string_dtor(&t);
    dk_fw_string_std_string_dtor(&n);
    shared_ptr sp = {(uint32_t)(block + 4), (uint32_t)block};
    dk_fw_view_view_push(v->native, &sp, 0);
    dk_fw_string_shared_ptr_release(&sp.ctl);
    return 0;
}

#include "key-route.inc"
