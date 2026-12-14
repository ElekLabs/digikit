/* core/input: the info table `input_keys_info` (keys_info.h). Data only. */
#include <stdint.h>
#include "keys_info.h"
#include "key_capture.h"
#include "key_seams.h"
#include "key_subscribers.h"

const uintptr_t input_keys_info[KEYS_INFO_WORDS] = {
    KEYS_INFO_MAGIC,
    KEYS_INFO_VERSION,
    KEY_SUBSCRIBER_SLOTS,
    (uintptr_t)key_subscribe,
    (uintptr_t)key_unsubscribe,
    (uintptr_t)key_new_down,
    (uintptr_t)key_claim,
    (uintptr_t)key_route_set,
    (uintptr_t)key_unwind,
    (uintptr_t)key_capture_state.entry,
    KEY_CAPTURE_KEYS,
    (uintptr_t)key_capture_state.counter,
    KC_COUNTERS,
};
