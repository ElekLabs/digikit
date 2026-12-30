/* core/input's KeyCapture for the C harness: the functions of src/key_capture.rs, over the real Rust owner (crate dkrt-input-keys). */
#ifndef KEY_CAPTURE_RIG_H
#define KEY_CAPTURE_RIG_H

#include <stddef.h>
#include <stdint.h>

typedef int32_t (*hk_route_fn)(uint32_t cookie, uint32_t code, uint32_t flags);
typedef uint32_t (*hk_subscriber_fn)(void *vc, const void *ev);

/* A new capture whose route is `route`, and no subscriber. */
void hk_reset(hk_route_fn route);
int32_t hk_new_down(uint32_t code);
void hk_claim(uint32_t code, uint32_t cookie);
void hk_unwind(uint32_t cookie, int32_t call);
/* One event through the capture alone: 1 when it is consumed. */
int32_t hk_dispatch(uint32_t code, uint32_t flags);
/* One event through the whole walk, subscribers first: 1 when it is consumed. */
uint32_t hk_walk(void *vc, const void *event);
int32_t hk_subscribe(hk_subscriber_fn subscriber);
int32_t hk_unsubscribe(hk_subscriber_fn subscriber);
/* The receiver word of a key (kind in the top byte), 0 while it is up. */
uint32_t hk_receiver(uint32_t code);
uint32_t hk_counter(size_t which);

#endif
