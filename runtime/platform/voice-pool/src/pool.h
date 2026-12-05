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
    uint8_t
        how; /* 0 a free slot, 1 a held note cut (steal), 2 after a fade, 3 a second note (PARA), 4 a second note with a retrig */
} vp_log_entry;

extern uint8_t vp_voices[16];    /* VOICES per track: 1 to 16 reserved voices (0 is 1), VP_DYN */
#define VP_DYN 0xff              /* VOICES DYN: the track plays on the voices no track reserves */
uint32_t vp_reserve(uint32_t t); /* the voices track t reserves, 0 for DYN */
int vp_poly(uint32_t t);         /* more than one voice: DYN or a reservation of 2 and more */
extern uint8_t vp_para[16];      /* PARA per track (below) */

/* PARA: what a note does when its track has no free voice (or is at its VOICES count): OFF steals as before; the other modes pair it onto one of
   the track's voices as a second note (Delia style): TIME onto the voice whose note started last, DIST onto the voice nearest in pitch; RTRG also
   starts the voice's envelopes and LFOs again. */
#define VP_PARA_OFF 0
#define VP_PARA_TIME 1
#define VP_PARA_TIME_RTRG 2
#define VP_PARA_DIST 3
#define VP_PARA_DIST_RTRG 4

/* ANALOG (src/analog.c): per track 0..127, the virtual voices (4, 5, 6, 8) and BACKTRACK (lowest free virtual voice) instead of round robin,
   or RANDOM (fresh offsets for each note; the count is ignored). */
#define VP_VCM_BACKTRACK 0x80
#define VP_VCM_RANDOM 0x40
extern uint8_t vp_analog[16];
extern uint8_t vp_vcm[16];
uint32_t vp_vcm_count(uint32_t t);
uint32_t vp_analog_assign(uint32_t t, uint32_t held);
int32_t vp_analog_cents(uint32_t t, uint32_t vv, uint32_t pn, uint32_t now);
void vp_analog_sound(uint32_t t, uint32_t vv, volatile uint8_t *snd);

void vp_note_on(uint32_t track, const uint8_t *entry, uint8_t *ev);
void vp_note_off(uint32_t track, const uint8_t *entry, const uint8_t *ev);
void vp_frame(void);
uint32_t vp_track_not_midi(void *obj, uint32_t track);

#endif
