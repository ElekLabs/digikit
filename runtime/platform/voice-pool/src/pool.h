/* core/voice-pool: the state the device test reads and the switch (ctl.c) sets. */
#ifndef VOICE_POOL_H
#define VOICE_POOL_H
#include <stdint.h>

#define VP_LOG 32 /* note starts kept in vp_log */
#define VP_FADE 2 /* blocks a slot that changes track is faded before its new note */

typedef struct {
    uint32_t block; /* the block counter of vp_frame */
    uint8_t track;
    uint8_t slot;
    uint8_t note; /* transposed note */
    uint8_t how;  /* 0 a free slot, 1 a held note cut (steal), 2 after a fade */
} vp_log_entry;

extern uint8_t vp_voices[16]; /* VOICES per track, 1 to 16 (0 is 1) */

void vp_note_on(uint32_t track, const uint8_t *entry, const uint8_t *ev);
void vp_note_off(uint32_t track, const uint8_t *entry, const uint8_t *ev);
void vp_frame(void);
uint32_t vp_track_not_midi(void *obj, uint32_t track);

#endif
