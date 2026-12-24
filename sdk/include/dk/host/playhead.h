/**
 * @file dk/host/playhead.h
 *
 * A playhead word tells where a voice on a DSP host plays in its sample, so that a page can show it.
 *
 * Use it in a peer voice that plays a sample. Keep one 32-bit word in the voice state. Export its place as the global const `<prefix>_playhead`, a `dk_voice_playhead`.
 * `<prefix>` is the `dsp` name of your `[[machine]]`, else its id with `-` changed to `_`. A voice without this export has no playhead.
 *
 * Store `dk_playhead_pack(slot, frame)` in each render in which the voice sounds, with the frame at the end of the block. Store 0 in the render in which it ends, or cannot play.
 * The slot is your own number; the runtime only passes it on. The frame counts samples at the rate of the sample.
 *
 * The word must be in the first `state_clear_bytes` bytes of the state, at a multiple of 4.
 */
#ifndef DK_HOST_PLAYHEAD_H
#define DK_HOST_PLAYHEAD_H
/* For maintainers: hand-written. The voice host (runtime/platform/peer-audio) copies the word of the selected track to MAIN once in each frame, only while the voice runs. The layout is
   `dkrt_abi::playhead::pack` (runtime/core/abi/src/playhead.rs) and sdk/dsp/contract/dk_playhead.inc: bit 31 active, bits 25 to 28 the slot, bits 0 to 24 the frame. Bits 29 and 30 are the
   host's (the generation of MAIN's selection), so a voice leaves them 0. patchkit packs the export into the header of the voice (payload.h, DKPV 4). A runtime test reads the numbers below
   from this file and checks that `pack` agrees. */

#include <stdint.h>

#define DK_PLAYHEAD_ACTIVE 0x80000000u
#define DK_PLAYHEAD_SLOT_SHIFT 25
#define DK_PLAYHEAD_SLOTS 16u
#define DK_PLAYHEAD_FRAME_MAX 0x1ffffffu
#define DK_PLAYHEAD_GENERATION_SHIFT 29
#define DK_PLAYHEAD_GENERATIONS 4u
#define DK_PLAYHEAD_WIRE_TRACK_MASK 0x1fu

/** Where a voice keeps its playhead word. */
typedef struct dk_voice_playhead {
    uint32_t
        state_offset; /**< the byte offset in the state: a multiple of 4, in the first `state_clear_bytes` bytes */
} dk_voice_playhead;

/**
 * Returns the word of a voice that plays a slot. A frame past `DK_PLAYHEAD_FRAME_MAX` is stored as that value, and the page then shows no playhead.
 * @param slot your sample number, 0 to 15
 * @param frame the frame in the sample
 * @return the word; 0 when `slot` is 16 or more
 */
static inline __attribute__((always_inline)) uint32_t dk_playhead_pack(uint32_t slot,
                                                                       uint32_t frame)
{
    if (slot >= DK_PLAYHEAD_SLOTS)
        return 0;
    if (frame > DK_PLAYHEAD_FRAME_MAX)
        frame = DK_PLAYHEAD_FRAME_MAX;
    return DK_PLAYHEAD_ACTIVE | (slot << DK_PLAYHEAD_SLOT_SHIFT) | frame;
}

#endif
