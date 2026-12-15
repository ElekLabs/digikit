/* The close path of a view (view_pool.h `ui_views_gone`): the order of docs/plans/shortcuts.md 8.5a. */
#include "view_slot.h"

void ui_views_gone(ui_views *p, uint32_t slot)
{
    ui_view *v;
    void (*closed)(void *);
    void *arg;
    if (slot >= DK_UI_VIEWS)
        return;
    v = &p->v[slot];
    if (v->state == UI_VIEW_FREE)
        return;
    closed = v->desc.closed;
    arg = v->desc.arg;
    p->fw->emit(p->fw->fw, DK_LOG_VIEW_CLOSED, DK_LOG_F_KEEP, v->owner, slot, 0);
    /* 1. closing: a close from inside `key` is a no-op and the slot cannot be taken */
    v->state = UI_VIEW_CLOSING;
    /* 2. the keys the view still holds get a synthetic up, with the desc intact; core/input leaves them orphans (the real up is consumed there) */
    p->fw->key_unwind(p->fw->fw, cookie_make(slot, v->count), 1);
    /* 3. free before `closed`: it may open a view and get this slot */
    v->state = UI_VIEW_FREE;
    v->fw_view = 0;
    v->owner = 0;
    ui_view_clear_desc(v);
    if (closed)
        closed(arg);
}
