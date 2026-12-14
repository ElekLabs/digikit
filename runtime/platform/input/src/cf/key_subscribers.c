/* core/input: the table of key subscribers. The slots belong to this file and to the platform table that names them: callers subscribe and unsubscribe, key_walk.c offers events to them. */
#include <stdint.h>
#include "cf/key_subscribers.h"

/* the code is placed as it is: no jump tables (data in the code) */
#ifdef __m68k__
#pragma GCC optimize("no-jump-tables")
#endif

/* an empty slot is null; the file's .bss starts all empty. Global: it is the column of the platform table `key_subscribers` (module.toml `[[table]]`), whose vacant value is null */
key_subscriber key_slots[KEY_SUBSCRIBER_SLOTS];

int32_t key_subscribe(key_subscriber fn)
{
    if (!fn)
        return KEYS_NONE;
    int32_t free_slot = KEYS_FULL;
    for (uint32_t i = 0; i < KEY_SUBSCRIBER_SLOTS; i++) {
        if (key_slots[i] == fn)
            return KEYS_DUPLICATE;
        if (!key_slots[i] && free_slot == KEYS_FULL)
            free_slot = (int32_t)i;
    }
    if (free_slot != KEYS_FULL)
        key_slots[free_slot] = fn;
    return free_slot;
}

int32_t key_unsubscribe(key_subscriber fn)
{
    if (!fn)
        return KEYS_NONE;
    for (uint32_t i = 0; i < KEY_SUBSCRIBER_SLOTS; i++) {
        if (key_slots[i] == fn) {
            key_slots[i] = 0;
            return KEYS_OK;
        }
    }
    return KEYS_NONE;
}
