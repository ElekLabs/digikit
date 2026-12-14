/* core/input: the Receiver of a key, one 32-bit value in the capture table (key_capture.h). The kind is the top byte; the payload is the 24 bits below it. Pure encoders and readers: no state. */
#ifndef KEY_RECEIVER_H
#define KEY_RECEIVER_H

#include <stdint.h>

enum {
    KEY_RECV_NONE = 0,       /* the key is up */
    KEY_RECV_FIRMWARE = 1,   /* the down went on to the stock walker */
    KEY_RECV_SUBSCRIBER = 2, /* payload: the slot of the subscriber that claimed the down */
    KEY_RECV_ROUTED =
        3, /* payload: the cookie of the module view that took the down (24 bits, defined by core/ui) */
    KEY_RECV_ORPHAN = 4 /* the receiver went away with the key still down */
};

#define KEY_RECV_SHIFT 24u
#define KEY_RECV_PAYLOAD_MASK 0x00ffffffu

static inline uint32_t receiver_make(uint32_t kind, uint32_t payload)
{
    return (kind << KEY_RECV_SHIFT) | (payload & KEY_RECV_PAYLOAD_MASK);
}
static inline uint32_t receiver_firmware(void)
{
    return receiver_make(KEY_RECV_FIRMWARE, 0);
}
static inline uint32_t receiver_subscriber(uint32_t slot)
{
    return receiver_make(KEY_RECV_SUBSCRIBER, slot);
}
static inline uint32_t receiver_routed(uint32_t cookie)
{
    return receiver_make(KEY_RECV_ROUTED, cookie);
}
static inline uint32_t receiver_orphan(void)
{
    return receiver_make(KEY_RECV_ORPHAN, 0);
}
static inline uint32_t receiver_kind(uint32_t r)
{
    return r >> KEY_RECV_SHIFT;
}
static inline uint32_t receiver_payload(uint32_t r)
{
    return r & KEY_RECV_PAYLOAD_MASK;
}

#endif
