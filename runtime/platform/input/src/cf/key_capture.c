/* core/input: KeyCapture (key_capture.h). */
#include <stddef.h>
#include "key_capture.h"

#ifdef __m68k__
#pragma GCC optimize("no-jump-tables")
#endif

_Static_assert(offsetof(key_capture, counter) == 0 && KC_MASKED == 0,
               "key-walk.s adds to the first word of the struct");

void key_capture_begin(key_capture *c, uint32_t code, uint32_t flags)
{
    c->code = code;
    c->down = (flags & KEY_FLAG_PRESS) != 0;
    c->new_down = 0;
    c->claimed = 0;
    c->tracked = code < KEY_CAPTURE_KEYS;
    if (!c->tracked) {
        c->counter[KC_RANGE]++;
        return;
    }
    if (c->down && !(flags & KEY_FLAG_REPEAT)) {
        if (c->entry[code] != 0)
            c->counter[KC_STALE]++;
        c->entry[code] = receiver_firmware();
        c->new_down = 1;
    }
}

int key_capture_claim_subscriber(key_capture *c, uint32_t slot)
{
    if (!c->new_down || c->claimed)
        return 0;
    c->claimed = 1;
    c->entry[c->code] = receiver_subscriber(slot);
    c->counter[KC_CLAIMED_SUBSCRIBER]++;
    return 1;
}

int key_capture_new_down(const key_capture *c, uint32_t code)
{
    return c->new_down && !c->claimed && c->code == code;
}

void key_capture_claim_view(key_capture *c, uint32_t code, uint32_t cookie)
{
    if (!key_capture_new_down(c, code))
        return;
    c->claimed = 1;
    c->entry[code] = receiver_routed(cookie);
    c->counter[KC_CLAIMED_VIEW]++;
}

int key_capture_dispatch(key_capture *c, uint32_t flags, uint32_t live)
{
    uint32_t r;
    int consume = 0;
    if (!c->tracked)
        return 0;
    r = c->entry[c->code];
    switch (receiver_kind(r)) {
    case KEY_RECV_SUBSCRIBER:
        /* its subscriber answered already (the walk offered it the event); a slot that is empty now went away with the key down */
        if (!((live >> receiver_payload(r)) & 1u))
            c->counter[KC_ORPHAN]++;
        consume = 1;
        break;
    case KEY_RECV_ROUTED:
        if (c->route) {
            c->counter[KC_ROUTED]++;
            c->route(receiver_payload(r), c->code, flags);
        } else {
            c->counter[KC_ORPHAN]++;
        }
        consume = 1;
        break;
    case KEY_RECV_ORPHAN:
        c->counter[KC_ORPHAN]++;
        consume = 1;
        break;
    default: /* FIRMWARE, or no entry: the stock walker */
        break;
    }
    if (!c->down)
        c->entry[c->code] = 0;
    return consume;
}

void key_capture_unwind(key_capture *c, uint32_t cookie, int call)
{
    for (uint32_t k = 0; k < KEY_CAPTURE_KEYS; k++) {
        if (c->entry[k] != receiver_routed(cookie))
            continue;
        /* the entry is ORPHAN before the call: a route that unwinds again finds nothing */
        c->entry[k] = receiver_orphan();
        if (call && c->route)
            c->route(cookie, k, KEY_FLAG_SYNTHETIC);
    }
}

void key_capture_route_set(key_capture *c, key_route_fn route)
{
    c->route = route;
}
