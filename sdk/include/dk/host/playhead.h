/* <dk/host/playhead.h>: the playhead of a peer voice. Hand-written.

   A voice that plays a sample tells the page that shows it where it is playing. On the peer (the Syntakt) the voice keeps one 32-bit word in its own state and the voice host (runtime/platform/peer-audio) copies the word
   of the selected track to MAIN once in every frame. The voice exports the byte offset of that word as the global const `<prefix>_playhead` (a `dk_voice_playhead`) next to its `<prefix>_desc` (<prefix> is the `dsp` of its
   `[[machine]]`, else its id with `-` as `_`); patchkit packs it into the header of the voice (payload.h, DKPV 4). A voice without the export has no playhead: the page is told so, once.

   The word is the layout of `dkrt_abi::playhead::pack` (runtime/core/abi/src/playhead.rs), the same word the SHARC voices store (sdk/dsp/contract/dk_playhead.inc): bit 31 active, bits 25 to 28 the slot, bits 0 to 24 the
   frame, the voice's cursor: an index into the sample at the sample's own rate. The slot is the module's own value (SHOT: the entry of the pool the voice plays); the runtime carries it and does not read it. Bits 29 and
   30 are the host's: it replaces them with the generation of MAIN's selection when it hands the word out, so a voice leaves them zero. A frame past DK_PLAYHEAD_FRAME_MAX is clamped to it, never wrapped; the runtime
   refuses that value. A test of the runtime reads the numbers below from this file and checks that `pack` agrees.

   Rules:
   - The word lies inside the first `state_clear_bytes` bytes of the state (<dk/machines/gen/machine.h>), which note_on clears, and its offset is a multiple of 4.
   - The voice stores the packed word in every render in which it sounds, with the cursor of the end of the block, and stores 0 in the render in which it ends (and when it cannot play). The host hands the word out only
     while the voice runs, so the word of a voice that was killed, retired or faulted is never read, whatever it holds.
   - It costs one store a block, whether or not the track is selected; the host copies the word of the selected track only. */
#ifndef DK_HOST_PLAYHEAD_H
#define DK_HOST_PLAYHEAD_H

#include <stdint.h>

#define DK_PLAYHEAD_ACTIVE 0x80000000u
#define DK_PLAYHEAD_SLOT_SHIFT 25
#define DK_PLAYHEAD_SLOTS 16u
#define DK_PLAYHEAD_FRAME_MAX 0x1ffffffu
#define DK_PLAYHEAD_GENERATION_SHIFT 29
#define DK_PLAYHEAD_GENERATIONS 4u
#define DK_PLAYHEAD_WIRE_TRACK_MASK 0x1fu

/** Where a voice keeps its playhead word. The voice exports it. */
typedef struct dk_voice_playhead {
    uint32_t
        state_offset; /* a multiple of 4, inside the first state_clear_bytes bytes of the state */
} dk_voice_playhead;

/* The word of an active voice that plays `slot` at `frame`. A frame past DK_PLAYHEAD_FRAME_MAX is clamped; a slot past the slots a word names has no word (0). */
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
