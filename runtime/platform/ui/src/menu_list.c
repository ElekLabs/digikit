/* The own View vtables of a list and of a text page, the keys of a list and a text page, and the check marks (menu.h). A list and a text page get a copy of the firmware's View vtable (core/ui's own
   RAM, one per kind, written once) with slot 4 (paint) and slot 2 (key) replaced; a text page also gets a copy of the encoder vtable (View + 4) with slot 2 replaced. The replacements call the stock
   thunk for everything they do not handle. */
#include <stddef.h>
#include <dk/platform/ui.h>
#include <dk/ui/metrics/list.h>
#include "dk_fw_draw.h"
#include "dk_fw_menu.h"
#include "dk_fw_text.h"
#include "fw_view.h"
#include "menu.h"
#include "menu_unload.h"
#include "dkrt.h"
#include "owner_call.h"
#include "view_pool.h"

/* The key ids of the firmware's key events (the id at +0xc of the event): the device's `[input.keys]` (YES, LEVEL_PUSH as the second YES, NO, RIGHT) and `[input.key_flags]`, in the per-device object src/keys/<dev>.s. */
extern const uint32_t dk_ui_view_keys[6];
#define KEY_YES (dk_ui_view_keys[0])
/* KEY_YES2 is the id of LEVEL_PUSH, a second key that the stock handler treats like YES. */
#define KEY_YES2 (dk_ui_view_keys[1])
#define KEY_NO (dk_ui_view_keys[2])
#define KEY_RIGHT (dk_ui_view_keys[3])
/* The flags word of a key event (+0x10): the bit set on a press (the move keys act on it) and the bit set on a release (YES and NO act on it), as the firmware's own
   handler reads them. Device data: `[input.key_flags]`. */
#define KEYFL_PRESS (1u << dk_ui_view_keys[4])
#define KEYFL_RELEASE (1u << dk_ui_view_keys[5])

/* ---- own View vtables ------------------------------------------------------------------------------------------------- */

static uint32_t g_text_vt[VT_WORDS];
static uint32_t g_text_enc_vt[ENC_VT_WORDS];
static uint32_t g_list_vt[VT_WORDS];
/* the stock handlers: words of the firmware vtable (32 bits on the device); uintptr_t so that the host test can point them at a fake */
static uintptr_t g_text_stock_paint;
static uintptr_t g_text_stock_key;
static uintptr_t g_text_stock_enc;
static uintptr_t g_list_stock_paint;
static uintptr_t g_list_stock_key;

/* The stock slots of these views that we replace are thunks that start with `moveq #-0x38,d0` (0x70c8, the View's: key and paint) or `moveq #-0x3c,d0` (0x70c4, the encoder's). */
enum { THUNK_VIEW = 0x70c8, THUNK_ENCODER = 0x70c4 };
static int is_thunk(uint32_t addr, uint16_t word)
{
    return *(const uint16_t *)addr == word;
}

/* The firmware's code of the level encoder in a key event of the encoder vtable (the id at +0xc): rotation 9 of the device's `[panel]` (DT2, DN2 and ST alike; the stock handler tests it
   at DT2 0x4011a990, DN2 0x4011c304, ST 0x400ff696). The delta is the word at +0x10 and the byte at +0x14 is set while the encoder is pushed. */
#define ENC_LEVEL 9
#define ENC_AT (VIEW_AT + 4) /* the encoder vtable's pointer sits next to the View's */
/* A cursor row that is in no window: the stock paint highlights none. */
#define TEXT_NO_CURSOR 0x7fffffff

static dk_ui_menu *text_menu_of(const uint8_t *obj)
{
    dk_ui_menu *m = *(dk_ui_menu **)(obj + TEXT_EXT_AT);
    return m && m->d ? m : 0;
}

/* A text page is a scroll view: its top row is the page's own (dkrt_ui_text_*), written into the stock view's scroll word for the stock paint, which draws the rows from there. The stock paint
   (DT2 0x4011a234, DN2 0x4011bba8) reads the scroll word through the vtable getter at +0x38 and highlights the window row that the cursor getter at +0x3c names (Menu +0x18); the page has
   no selection, so the cursor names no row for the length of that one call and is put back after it. The stock key handler (DT2 0x4011a660) reads the selection (getter +0x24), never the
   cursor. docs/findings/232-text-page-stock-paint.md. */
static void text_paint(uint8_t *view, uint8_t *canvas)
{
    uint8_t *obj = view - VIEW_AT;
    dk_ui_menu *m = text_menu_of(obj);
    CompactVerticalMenuView *v = (CompactVerticalMenuView *)obj;
    uint32_t cursor = v->cursor;
    if (m) {
        dkrt_ui_text_rows((uint8_t *)m->text, (uint32_t)ui_menu_rows_of(obj),
                          DK_LIST_SETTINGS_VISIBLE);
        v->scroll = dkrt_ui_text_top((const uint8_t *)m->text);
        v->cursor = TEXT_NO_CURSOR;
    }
    ((void (*)(uint8_t *, uint8_t *))g_text_stock_paint)(view, canvas);
    v->cursor = cursor;
}

/* UP, DOWN (a row, with FUNC a page) of a text page move the page from the first press; every other key is the stock handler's (NO closes the page). */
static uint32_t text_key(uint8_t *view, uint8_t *ev)
{
    dk_ui_menu *m = text_menu_of(view - VIEW_AT);
    uint32_t step = m ? dkrt_ui_text_key((uint8_t *)m->text, dkrt_blocks(),
                                         ui_key_of_code(read_u32(ev + 0xc)), read_u32(ev + 0x10))
                      : DKRT_UI_TEXT_UNHANDLED;
    if (step == DKRT_UI_TEXT_MOVED)
        ui_menu_invalidate(m);
    if (step != DKRT_UI_TEXT_UNHANDLED)
        return 1;
    return ((uint32_t (*)(uint8_t *, uint8_t *))g_text_stock_key)(view, ev);
}

/* The level encoder moves the page by the list's turn feel; `view` is the encoder sub-object. */
static uint32_t text_enc(uint8_t *view, uint8_t *ev)
{
    dk_ui_menu *m = text_menu_of(view - ENC_AT);
    uint32_t step = DKRT_UI_TEXT_UNHANDLED;
    if (m && read_u32(ev + 0xc) == ENC_LEVEL)
        step = dkrt_ui_text_turn((uint8_t *)m->text, dkrt_blocks(), (int32_t)read_u32(ev + 0x10),
                                 ((const uint8_t *)ev)[0x14] != 0);
    if (step == DKRT_UI_TEXT_MOVED)
        ui_menu_invalidate(m);
    if (step != DKRT_UI_TEXT_UNHANDLED)
        return 1;
    return ((uint32_t (*)(uint8_t *, uint8_t *))g_text_stock_enc)(view, ev);
}

/* A list with no rows. The firmware's list code is not made for an empty Menu (its paint, LED and key code read the item at the
   selection), so an empty list keeps one hidden item (see refill) and its paint is ours: the title bar and the descriptor's empty
   text, centred. The bar is drawn as the stock paint draws it: clear the bar, the title (flags 2 at x 0x40, y 0x41 minus the field at
   +0x84, which is 7), the two side lines, then an invert fill of the inside (y counts from the bottom). */
static void list_paint(uint8_t *view, uint8_t *canvas)
{
    uint8_t *obj = view - VIEW_AT;
    dk_ui_menu *m = *(dk_ui_menu **)(obj + POP_EXT_AT);
    if (!m || !m->d || m->n != 0) {
        ((void (*)(uint8_t *, uint8_t *))g_list_stock_paint)(view, canvas);
        return;
    }
    const CompactVerticalMenuView *c = (const CompactVerticalMenuView *)obj;
    int d = (int)read_u32(obj + 0x84);
    int x0 = c->x, x1 = c->x + (int)c->width - 1;
    const char *title = (const char *)c->title;
    dk_fw_draw_fill_rect(canvas, 0, 0x3f, 0x7f, 0x40 - d, 0);
    if (title)
        dk_fw_text_draw_fmt(canvas, obj + CMP_FONT_AT, 0x40, 0x41 - d, 2, "%s", title);
    dk_fw_draw_fill_rect(canvas, x0, 0x3e, x0, 0x41 - d, -1);
    dk_fw_draw_fill_rect(canvas, x1, 0x3e, x1, 0x41 - d, -1);
    dk_fw_draw_fill_rect(canvas, x0 + 1, 0x3f, x1 - 1, 0x40 - d, -1);
    if (m->d->empty)
        dk_fw_text_draw_fmt(canvas, obj + CMP_FONT_AT, 0x40, 0x1c, 2, "%s", m->d->empty);
}

static void toggle_check(dk_ui_menu *m, int row_);

static void open_panel(dk_ui_menu *m)
{
    dk_ui_menu *pm = m->panel;
    uint8_t *obj = m->obj;
    int row_ = (int)((MenuWithPopoutSideBarsView *)obj)->main.selected;
    if (!pm || !m->d->panel || row_ < 0 || row_ >= m->n)
        return;
    dk_fw_menu_clear_items(pm->obj);
    pm->n = 0;
    pm->filling = 1;
    uint32_t as = ui_owner_enter(ui_menu_unload_owner_of(m));
    m->d->panel(pm, row_, m->d->arg);
    ui_owner_leave(as);
    pm->filling = 0;
    if (pm->n > 0)
        dk_fw_menu_popout_set_active(obj, pm->obj);
}

/* The module's `back` of the descriptor, as its owner. */
static int run_back(dk_ui_menu *m)
{
    uint32_t as = ui_owner_enter(ui_menu_unload_owner_of(m));
    int r = m->d->back(m->d->arg);
    ui_owner_leave(as);
    return r;
}

/* Keys of a list. Everything not handled here goes to the stock handler (focus moves, cursor, NO closes). */
static uint32_t list_key(uint8_t *view, uint8_t *ev)
{
    uint8_t *obj = view - VIEW_AT;
    dk_ui_menu *m = *(dk_ui_menu **)(obj + POP_EXT_AT);
    MenuWithPopoutSideBarsView *p = (MenuWithPopoutSideBarsView *)obj;
    uint32_t id = read_u32(ev + 0xc), fl = read_u32(ev + 0x10);
    if (m && m->d && p->active == (uint32_t)obj) {
        if (id == KEY_NO && (fl & KEYFL_RELEASE) && m->d->back && run_back(m) == 1)
            return 1;
        /* only the hidden item: YES and RIGHT have nothing to act on or open; every other key (NO, the cursor keys, an unknown one) is the stock handler's */
        if (m->n == 0 && (id == KEY_YES || id == KEY_YES2 || id == KEY_RIGHT))
            return 1;
        if (m->n == 0)
            return ((uint32_t (*)(uint8_t *, uint8_t *))g_list_stock_key)(view, ev);
        if (id == KEY_RIGHT && (fl & KEYFL_PRESS) && m->d->panel && p->has_right) {
            open_panel(m);
            return 1;
        }
        if ((id == KEY_YES || id == KEY_YES2) && (fl & KEYFL_RELEASE) && m->d->check) {
            int row_ = (int)p->main.selected;
            if (row_ >= 0 && row_ < m->n)
                toggle_check(m, row_);
            return 1;
        }
    }
    return ((uint32_t (*)(uint8_t *, uint8_t *))g_list_stock_key)(view, ev);
}

/* A slot of a vtable that is replaced: the slot, the replacement, where the stock word is kept and the thunk it must be. */
typedef struct own_slot {
    int slot;
    void *fn;
    uintptr_t *stock;
    uint16_t thunk;
} own_slot;

/* Copies the vtable that the pointer at `at` holds (`words` words from its header) into `copy` once and replaces `n` slots of the copy. 0 when a slot is not the thunk it was expected to be;
   nothing is written then. The object's pointer is not touched: `own_point` does that, so that a pair of tables is taken whole or not at all. */
static int own_prepare(const uint8_t *at, uint32_t *copy, int words, const own_slot *s, int n)
{
    uint32_t *old = *(uint32_t **)at;
    if (old == &copy[2] || *s[0].stock)
        return 1;
    for (int k = 0; k < n; k++)
        if (!is_thunk(old[s[k].slot], s[k].thunk))
            return 0;
    for (int i = 0; i < words; i++)
        copy[i] = old[i - 2];
    for (int k = 0; k < n; k++) {
        *s[k].stock = copy[2 + s[k].slot];
        copy[2 + s[k].slot] = (uint32_t)s[k].fn;
    }
    return 1;
}

static void own_point(uint8_t *at, uint32_t *copy)
{
    *(uint32_t **)at = &copy[2];
}

int ui_list_vtable_own(uint8_t *obj)
{
    static const own_slot s[2] = {{VT_PAINT, (void *)list_paint, &g_list_stock_paint, THUNK_VIEW},
                                  {VT_KEY, (void *)list_key, &g_list_stock_key, THUNK_VIEW}};
    if (!own_prepare(obj + VIEW_AT, g_list_vt, VT_WORDS, s, 2))
        return 0;
    own_point(obj + VIEW_AT, g_list_vt);
    return 1;
}

int ui_text_vtable_own(uint8_t *obj)
{
    static const own_slot view[2] = {
        {VT_PAINT, (void *)text_paint, &g_text_stock_paint, THUNK_VIEW},
        {VT_KEY, (void *)text_key, &g_text_stock_key, THUNK_VIEW}};
    static const own_slot enc[1] = {
        {VT_ENCODER, (void *)text_enc, &g_text_stock_enc, THUNK_ENCODER}};
    if (!own_prepare(obj + VIEW_AT, g_text_vt, VT_WORDS, view, 2) ||
        !own_prepare(obj + ENC_AT, g_text_enc_vt, ENC_VT_WORDS, enc, 1))
        return 0;
    own_point(obj + VIEW_AT, g_text_vt);
    own_point(obj + ENC_AT, g_text_enc_vt);
    return 1;
}

/* ---- check marks ------------------------------------------------------------------------------------------------------ */

static int ui_checked(const dk_ui_menu *list, int row_)
{
    if (!list || list->kind != K_LIST || row_ < 0)
        return 0;
    return dk_fw_menu_is_checked(list->obj, row_) & 1;
}

static void ui_check(dk_ui_menu *list, int row_, int on)
{
    if (!list || list->kind != K_LIST || row_ < 0)
        return;
    int cur = ui_checked(list, row_);
    if (on && !cur)
        dk_fw_menu_check(list->obj, row_);
    else if (!on && cur)
        dk_fw_menu_uncheck(list->obj, row_);
    ui_menu_invalidate(list);
}

static void toggle_check(dk_ui_menu *m, int row_)
{
    int on = !ui_checked(m, row_);
    ui_check(m, row_, on);
    if (m->d->check) {
        uint32_t as = ui_owner_enter(ui_menu_unload_owner_of(m));
        m->d->check(m->d->arg, row_, on);
        ui_owner_leave(as);
    }
}

void dk_ui_menu_check(dk_ui_menu *list, int32_t row, int32_t on)
{
    ui_check(list, (int)row, (int)on);
}

int32_t dk_ui_menu_checked(const dk_ui_menu *list, int32_t row)
{
    return ui_checked(list, (int)row);
}
