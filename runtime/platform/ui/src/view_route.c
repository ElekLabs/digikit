/* The route of a key event to the view that took the key's press (view_pool.h `ui_views_route`). */
#include "view_slot.h"

int ui_views_route(ui_views *p, uint32_t cookie, uint32_t code, uint32_t flags)
{
    uint32_t slot = cookie_slot(cookie);
    int synthetic = (flags & DK_UI_KEY_SYNTHETIC) != 0;
    ui_view *v;
    dk_key key;
    if (slot >= DK_UI_VIEWS)
        return 1;
    v = &p->v[slot];
    /* stale: the slot is free, or the view of that cookie is gone and the slot was reused */
    if (v->state == UI_VIEW_FREE || v->state == UI_VIEW_OPENING || v->count != cookie_count(cookie))
        return 1;
    /* the release of a key whose press queued an action: this view takes it, whatever the module says, so no action that the press queued sees a second key event */
    if (!(flags & DK_UI_KEY_DOWN) && !synthetic && ui_defer_released(p->defer, code))
        return 1;
    /* a closing view hears nothing but the synthetic up of its own close (view_unwind.c) */
    if ((v->state == UI_VIEW_CLOSING && !synthetic) || !(v->input || v->desc.key))
        return 1;
    key = ui_key_of_code(code);
    if (key == DK_KEY_NONE)
        return 1;
    if (synthetic)
        p->synthetic++;
    if (flags & DK_UI_KEY_DOWN) {
        ui_defer_enter(p->defer, code);
        ui_view_call_key(v, key, flags);
        ui_defer_leave(p->defer);
    } else {
        ui_view_call_key(v, key, flags);
    }
    if (synthetic)
        p->synthetic--;
    return 1;
}
