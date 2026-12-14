/* core/input: the info table `input_keys_info` (the image's info table, name "input_keys_info"): the calls and the tables that other modules and the device tests read. Version 2.
 * Words are pointer-sized link-time constants. A reader checks the magic and `version >= 2` before it uses a word past the first five. */
#ifndef KEYS_INFO_H
#define KEYS_INFO_H

#include <stdint.h>

#define KEYS_INFO_MAGIC 0x4b455953u /* 'KEYS' */
#define KEYS_INFO_VERSION 2u

enum keys_info_word {
    KEYS_INFO_W_MAGIC,
    KEYS_INFO_W_VERSION,
    KEYS_INFO_W_SLOTS,       /* KEY_SUBSCRIBER_SLOTS */
    KEYS_INFO_W_SUBSCRIBE,   /* int32_t key_subscribe(key_subscriber fn) */
    KEYS_INFO_W_UNSUBSCRIBE, /* int32_t key_unsubscribe(key_subscriber fn) */
    KEYS_INFO_W_NEW_DOWN, /* int32_t key_new_down(uint32_t code): 1 when the event being walked is a press of `code` that nobody has taken */
    KEYS_INFO_W_CLAIM, /* void key_claim(uint32_t code, uint32_t cookie): a module view took the new down `code` */
    KEYS_INFO_W_ROUTE_SET, /* void key_route_set(key_route_fn route): the function that delivers an event to the view of a cookie */
    KEYS_INFO_W_UNWIND, /* void key_unwind(uint32_t cookie, uint32_t call): the view of `cookie` lost its keys (call: deliver the synthetic ups) */
    KEYS_INFO_W_CAPTURE, /* uint32_t[KEYS_INFO_W_CAPTURE_LEN]: the capture table, one Receiver per firmware key index */
    KEYS_INFO_W_CAPTURE_LEN, /* KEY_CAPTURE_KEYS */
    KEYS_INFO_W_COUNTERS,    /* uint32_t[KEYS_INFO_W_COUNTERS_LEN]: enum key_counter */
    KEYS_INFO_W_COUNTERS_LEN,
    KEYS_INFO_WORDS
};

#endif
