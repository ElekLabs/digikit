/* core/input: KeyCapture, the owner of "who receives each key's up". One entry per firmware key index (the KeyEvent code, +0xc), each a Receiver (key_receiver.h).
 *
 * A key event passes through here in four steps, all in the UI task: `key_capture_begin` classifies it and looks the entry up; the subscribers are offered the event and a nonzero answer on a
 * new down is a claim (`key_capture_claim_subscriber`); `key_capture_dispatch` decides who receives it (consume, or pass to the stock walker) and clears the entry at an up; while the stock
 * walker runs, a module view that took a new down records itself (`key_capture_claim_view`). The rules are docs/plans/shortcuts.md 8.5.
 *
 * The state is the struct below; only key_capture.c changes it. `counter` stays the first member: key-walk.s adds to counter[KC_MASKED] at the label of that name. */
#ifndef KEY_CAPTURE_H
#define KEY_CAPTURE_H

#include <stdint.h>
#include "key_receiver.h"

#define KEY_CAPTURE_KEYS 64u

/* The reserved bit of the flags of a routed event: an up that core/input made up because the receiver lost the key (the view closed). */
#define KEY_FLAG_SYNTHETIC 0x80000000u
/* The flags of a press: bit 0 (`[input.key_flags] press = 0` of every device). */
#define KEY_FLAG_PRESS 1u
/* The flags of a repeat: a press with bit 3 also set (`[input.key_flags] repeat = 3` of every device; the value seen is 0x09, finding 155). */
#define KEY_FLAG_REPEAT 8u

enum key_counter {
    KC_MASKED, /* events the hook skipped (a nonzero interrupt mask): added to by key-walk.s, must stay 0 */
    KC_RANGE,  /* events with a key index of KEY_CAPTURE_KEYS or more: passed untracked */
    KC_ORPHAN, /* events consumed because their receiver went away */
    KC_ROUTED, /* events delivered to a module view */
    KC_CLAIMED_SUBSCRIBER,
    KC_CLAIMED_VIEW,
    KC_STALE, /* new downs that found an entry left over from an up that never came (a skipped up): the entry was replaced */
    KC_COUNTERS
};

/* `route(cookie, code, flags)`: core/ui's delivery of an event to a view; the return value is ignored (the event is consumed whatever it says). */
typedef int32_t (*key_route_fn)(uint32_t cookie, uint32_t code, uint32_t flags);

typedef struct key_capture {
    uint32_t counter[KC_COUNTERS]; /* first: see above */
    uint32_t entry[KEY_CAPTURE_KEYS];
    key_route_fn route;
    /* the event being walked */
    uint32_t code;
    uint8_t tracked;  /* its key index is in the table */
    uint8_t down;     /* a press */
    uint8_t new_down; /* a press that is not a repeat, not claimed by a view or a subscriber yet */
    uint8_t claimed;  /* a subscriber claimed it */
} key_capture;

/* Starts the event `code`/`flags`. A new down is a press without the repeat flag; the flag decides, never the entry. It records `FIRMWARE` at once (a claim replaces it), over an entry left
   by an up that never came (counted KC_STALE). */
void key_capture_begin(key_capture *c, uint32_t code, uint32_t flags);

/* Subscriber `slot` answered nonzero for the event being walked: a claim when it is a new down and nobody claimed it. Returns 1 when it is the claim. */
int key_capture_claim_subscriber(key_capture *c, uint32_t slot);

/* Is the event being walked, `code`, a new down that nobody has taken? The question of a module view before it uses the key. */
int key_capture_new_down(const key_capture *c, uint32_t code);

/* A module view took the new down `code`: its entry becomes ROUTED `cookie`. No effect unless `key_capture_new_down(c, code)`. */
void key_capture_claim_view(key_capture *c, uint32_t code, uint32_t cookie);

/* Decides the event being walked. `live` has bit n set when subscriber slot n holds a subscriber. Returns 1 to consume it (no release callback and no view sees it), 0 to pass it to the
   stock walker. SUBSCRIBER and ORPHAN entries consume; ROUTED calls `route` and consumes; FIRMWARE and no entry pass. At an up the entry is cleared. */
int key_capture_dispatch(key_capture *c, uint32_t flags, uint32_t live);

/* The module view `cookie` lost its keys: for each key that names it, `route(cookie, key, KEY_FLAG_SYNTHETIC)` when `call`, then the entry is ORPHAN. */
void key_capture_unwind(key_capture *c, uint32_t cookie, int call);

void key_capture_route_set(key_capture *c, key_route_fn route);

#endif
