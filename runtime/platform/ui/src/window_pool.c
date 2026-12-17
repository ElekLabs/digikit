/* The table of popup and progress handles (window_pool.h). */
#include "window_pool.h"

enum { SLOT_FREE, SLOT_RESERVED, SLOT_OPEN, SLOT_CLOSING };

static ui_window_slot *find(const ui_windows *p, uint32_t handle)
{
    if (!handle)
        return 0;
    for (uint32_t i = 0; i < DK_UI_WINDOWS; i++)
        if (p->slot[i].state != SLOT_FREE && p->slot[i].handle == handle)
            return (ui_window_slot *)&p->slot[i];
    return 0;
}

uint32_t ui_windows_reserve(ui_windows *p, uintptr_t owner, uint8_t kind)
{
    for (uint32_t i = 0; i < DK_UI_WINDOWS; i++) {
        ui_window_slot *s = &p->slot[i];
        if (s->state != SLOT_FREE)
            continue;
        if (++p->serial == 0)
            p->serial = 1;
        s->state = SLOT_RESERVED;
        s->kind = kind;
        s->handle = p->serial;
        s->owner = owner;
        s->win = 0;
        return s->handle;
    }
    return 0;
}

void ui_windows_attach(ui_windows *p, uint32_t handle, uint8_t *win)
{
    ui_window_slot *s = find(p, handle);
    if (s && s->state == SLOT_RESERVED) {
        s->state = SLOT_OPEN;
        s->win = win;
    }
}

uint8_t *ui_windows_window(const ui_windows *p, uint32_t handle, uint8_t kind)
{
    ui_window_slot *s = find(p, handle);
    return s && s->state == SLOT_OPEN && s->kind == kind ? s->win : 0;
}

uint8_t *ui_windows_request_close(ui_windows *p, uint32_t handle, uint8_t kind)
{
    ui_window_slot *s = find(p, handle);
    if (!s || s->state != SLOT_OPEN || s->kind != kind)
        return 0;
    s->state = SLOT_CLOSING;
    return s->win;
}

void ui_windows_gone(ui_windows *p, uint32_t handle)
{
    ui_window_slot *s = find(p, handle);
    if (s) {
        s->state = SLOT_FREE;
        s->win = 0;
        s->owner = 0;
        s->handle = 0;
    }
}

uint32_t ui_windows_close_owner(ui_windows *p, uintptr_t owner, uint8_t **wins, uint32_t max)
{
    uint32_t n = 0;
    for (uint32_t i = 0; i < DK_UI_WINDOWS && n < max; i++) {
        ui_window_slot *s = &p->slot[i];
        if (s->state != SLOT_OPEN || s->owner != owner)
            continue;
        s->state = SLOT_CLOSING;
        wins[n++] = s->win;
    }
    return n;
}
