/* PROTOTYPE (lane/mappings-look, never merged): what only the shortcut manager draws: the new keys of one action. */
#ifndef DK_LOOK_SHORTCUT_SCREENS_H
#define DK_LOOK_SHORTCUT_SCREENS_H
#include "key_caps.h"
#include "step_header.h"

typedef struct keys_page {
    const char *words; /* the header */
    const uint16_t *icon;
    const char *action;
    const char *hold, *press; /* the keys now, or the new keys */
    const char *yes;          /* NULL while no keys are pressed yet */
} keys_page;

static void keys_page_draw(const dk_canvas *c, const keys_page *p)
{
    step_header_draw(c, p->icon, p->words, 1, 0);
    mk_large_center(c, 64, 6, p->action);
    if (p->yes) {
        key_caps_draw_large(c, 64, 27, p->hold, p->press);
        c->text(c, 4, 54, p->yes);
        c->text(c, 124 - mk_w(c, "NO: CANCEL"), 54, "NO: CANCEL");
    } else {
        int w = mk_w(c, "NOW") + 5 + key_caps_draw(c, 0, 0, p->hold, p->press, 0), x = 64 - w / 2;
        c->text(c, x, 32, "NOW");
        key_caps_draw(c, x + mk_w(c, "NOW") + 5, 32, p->hold, p->press, 1);
        mk_center(c, 64, 54, "NO: CANCEL");
    }
}

#endif
