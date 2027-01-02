/* shot_voice.h: what the voices of SHOT share. The peer voice (src/voice/peer/shot.c, C on the ColdFire of a device without a SHARC DSP) and the
   SHARC voice (src/voice/dsp/shot.s) implement the same playback; one case table (tests/dsp/shot.dsp.ts) checks both: the SHARC voice on the
   rig, the peer voice on the host (tests/shot-peer-voice.integration.test.ts).

   The parameter words are those of src/shot_params.h, in the order SMP, START, END, PLAY, PITCH (unit << 8: 0 .. 0x7f00 is UI 0 .. 127).
   The decoding below is the contract; shot.s writes the same numbers as literals, because assembly cannot read a C header:
     SMP    pool index = word >> 8, clamped to 15 (a modulated word above the last slot selects it). An unpublished entry plays the nearest
            published one below it, else the nearest above; silent only when none is published. Latched at note-on.
     START, END  frame = round(frames * word / SHOT_WORD_SPAN), at most `frames`. Read every block, but a one-shot reads the START of note-on. An END
            at or before START gives the piece between them, never shorter than the closest knobs (src/shot_piece.h). A one-shot whose END comes
            down to the cursor plays on for the short fade and ends (shot_fade.h).
     PLAY   mode = word >> 8 by shot_play_of (src/shot_play.h): 0 REV, 1 REV.L, 2 FWD.L, 3 FWD, 6 REV.L+, 7 FWD.L+. Read every block; a change flips
            the direction at the cursor, and the old reading fades out under the new one. A change during that fade waits for its end.
     LOOP, XFD  the frame where the loop of REV.L+ and FWD.L+ begins (rounded as START), and the length of its fade (<dk/sample/loop_piece.h>,
            <dk/peer/loop_in_force.h>). Read every block.
     Moved markers  in a loop, START, LOOP, END and XFD count from the next pass (<dk/peer/loop_markers_in_force.h>). While a short fade runs they are not
            read: nothing moves the cursor under a fade.
     Loops  a cursor behind [START, END) (below it forward, above it in reverse) is not moved: it plays on into the piece. One past the far end
            wraps into it. When the block (32 frames of travel) can reach the far end, a cursor behind the piece goes into it at once.
     PITCH  SHOT_PITCH_NEUTRAL plays the note unchanged, each unit is 3/8 semitone.
   The cursor rate in frames per output sample, Q16.16, is srcrate / 48000 * 2^((note - 60 + (PITCH - NEUTRAL) * 3 / 2048) / 12), limited to
   1 .. SHOT_RATE_MAX. Every block is scaled by the stock gain; the block in which the voice ends falls by gain / 31 per sample (the end ramp).
   Differences: the SHARC voice is stereo (the SDK stereo kernel), the peer voice mono (the pool entry's one plane: the sample store of the peer folds stereo to (L + R) / 2; base_r is not read). */
#ifndef SHOT_VOICE_H
#define SHOT_VOICE_H
#include <dk/machines/gen/machine.h>
#include <dk/host/playhead.h>     /* dk_voice_playhead */
#include <dk/host/sample_store.h> /* dk_voice_pool */
#include <dk/host/voice_defaults.h>
#include <dk/peer/loop_in_force.h>
#include <dk/peer/loop_markers_in_force.h>
#include <dk/peer/pcm16_reader.h>
#include <dk/sample/pool.h>
#include <stddef.h>
#include <stdint.h>
#include "shot_fade.h"
#include "shot_params.h"
#include "shot_play.h"

#define SHOT_POOL_ENTRIES 16
#define SHOT_WORD_SPAN 0x7f00u /* START and END: the word of the last frame boundary */
#define SHOT_PITCH_NEUTRAL 0x4000
#define SHOT_RATE_MAX (64u << 16)       /* 64 frames per sample */
#define SHOT_GAIN_BITS 0x3ECF1AA0u      /* DK_SAMPLE_STOCK_GAIN as float32 (0.4045) */
#define SHOT_RAMP_STEP_BITS 0x3C55C8E7u /* gain / 31 as float32 */

/* The packer takes one text section and one data section: -ffunction-sections and -fdata-sections would give each symbol its own. */
#ifdef __m68k__
#define SHOT_TEXT __attribute__((section(".text.voice")))
#define SHOT_DATA __attribute__((section(".rodata.voice")))
/* The pool record holds the address of the PCM in the address space of the peer CPU. */
#define SHOT_PCM(base) ((const int16_t *)(uintptr_t)(base))
#else
#define SHOT_TEXT
#define SHOT_DATA
/* The host test keeps the PCM in tables: `base` is a handle (tests/voice-host.c). */
const int16_t *shot_host_pcm(uint32_t base);
#define SHOT_PCM(base) shot_host_pcm(base)
#endif

/* The cursor rate that the peer voice holds, with what it was computed from. `rate` 0: none. */
typedef struct shot_rate {
    int32_t pitch; /* dk_voice_in.pitch */
    int32_t knob;  /* the PITCH word */
    uint32_t hz;   /* the rate of the sample */
    uint32_t rate; /* Q16.16 */
} shot_rate;

/* A reading of the sample: what one block plays, from where its cursor is. */
typedef struct shot_reading {
    dk_pcm16_cursor cursor;
    dk_pcm16_region region;
    uint32_t rate;    /* Q16.16 */
    uint32_t reverse; /* 1: to lower frames */
    uint32_t fade;    /* the length of the loop's fade */
} shot_reading;

/* The state of a peer voice. Everything before `pool` is cleared at note-on; the pool records are written by the host and stay. */
typedef struct shot_state {
    uint32_t token; /* the token of the record at note-on; 0: nothing to play */
    uint32_t entry; /* the pool index */
    uint32_t done;
    int32_t index; /* the cursor: frame ... */
    uint32_t frac; /* ... and fraction, 0 .. 65535 */
    uint32_t
        playhead; /* the word the voice host hands to the page (<dk/host/playhead.h>): the cursor while the voice sounds, else 0 */
    shot_rate held;            /* cleared at note-on, so the first block computes it */
    dk_loop_in_force in_force; /* the loop and the fade that play; cleared at note-on */
    dk_loop_markers markers;   /* the markers of the pass that plays; cleared at note-on */
    uint32_t lead;             /* the frame of START beside them */
    uint32_t mode;             /* the PLAY mode that plays */
    int32_t start_word;        /* the START word of note-on, which a one-shot reads */
    shot_reading played;       /* the reading of the last block, its cursor not kept */
    shot_reading tail;         /* the reading that a turn left, fading out */
    uint32_t tail_left;        /* the blocks left of that fade */
    uint32_t ending;           /* the blocks left of a note that a marker ended */
    dk_sample_pool_entry pool[SHOT_POOL_ENTRIES];
    int32_t block
        [2]
        [DK_BLOCK]; /* the reads of one block: nothing is kept in them; here, not on the stack of the peer's audio interrupt */
} shot_state;

SHOT_TEXT int32_t shot_note_on(void *state, const dk_voice_in *in, const int32_t *params);
SHOT_TEXT int32_t shot_render(void *state, const dk_voice_in *in, const int32_t *params);
#endif
