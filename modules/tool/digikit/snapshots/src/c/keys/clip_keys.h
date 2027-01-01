/* clip_keys: FUNC + REC, STOP and PLAY, which the firmware takes as copy, paste and clear. On a screen of the module they never reach the firmware: who took the
   press takes the release, also with FUNC up by then. All zero is no key held. */
#ifndef DK_SNAPSHOTS_CLIP_KEYS_H
#define DK_SNAPSHOTS_CLIP_KEYS_H
#include <dk/platform/input_event.h>
#include <stdint.h>

typedef enum clip_key { CLIP_NONE, CLIP_COPY, CLIP_PASTE, CLIP_CLEAR } clip_key;

typedef struct clip_keys {
    uint8_t held; /* a bit for each key whose press was taken */
} clip_keys;

/* 1 when the event is taken. `*asked`: what a new press asks for, else CLIP_NONE. */
int clip_keys_take(clip_keys *keys, const dk_input_event *e, clip_key *asked);

#endif
