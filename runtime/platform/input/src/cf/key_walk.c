/* core/input: the key walk (key_walk.h), the decision table of docs/plans/shortcuts.md 8.5 rules 1 to 3: it asks KeySubscribers for each answer and KeyCapture what to do. */
#include "key_walk.h"
#include "key_seams.h"
#include "key_subscribers.h"

#ifdef __m68k__
#pragma GCC optimize("no-jump-tables")
#endif

/* the KeyEvent of the firmware: the key index at +0xc, the flags at +0x10 */
#define EV_CODE 0xcu
#define EV_FLAGS 0x10u

static uint32_t ev_word(const void *ev, uint32_t at)
{
    return *(const uint32_t *)((const uint8_t *)ev + at);
}

uint32_t key_walk_with(key_capture *c, void *vc, void *ev)
{
    uint32_t flags = ev_word(ev, EV_FLAGS);
    uint32_t live = 0;
    key_capture_begin(c, ev_word(ev, EV_CODE), flags);
    for (uint32_t i = 0; i < KEY_SUBSCRIBER_SLOTS; i++) {
        key_subscriber fn = key_slots[i];
        if (!fn)
            continue;
        live |= 1u << i;
        if (fn(vc, ev))
            key_capture_claim_subscriber(c, i);
    }
    return (uint32_t)key_capture_dispatch(c, flags, live);
}

uint32_t key_walk(void *vc, void *ev)
{
    return key_walk_with(&key_capture_state, vc, ev);
}
