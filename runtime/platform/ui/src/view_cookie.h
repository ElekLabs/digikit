/* core/ui: the cookie of a module view, the 24-bit word that core/input keeps for a key that the view took (the `View` receiver of core/input, `keys/src/receiver.rs`): the pool slot and the reuse count of the slot above it.
   core/input treats it as an opaque number and hands it back to the route function. The same word is the argument of a deferred close (view_pool.c). Pure functions: no state. */
#ifndef DK_UI_VIEW_COOKIE_H
#define DK_UI_VIEW_COOKIE_H
#include <stdint.h>

#define VIEW_COOKIE_COUNT_SHIFT 8u
#define VIEW_COOKIE_SLOT_MASK 0xffu

static inline uint32_t cookie_make(uint32_t slot, uint16_t count)
{
    return slot | ((uint32_t)count << VIEW_COOKIE_COUNT_SHIFT);
}
static inline uint32_t cookie_slot(uint32_t cookie)
{
    return cookie & VIEW_COOKIE_SLOT_MASK;
}
static inline uint32_t cookie_count(uint32_t cookie)
{
    return cookie >> VIEW_COOKIE_COUNT_SHIFT;
}

#endif
