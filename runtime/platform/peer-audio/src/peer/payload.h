#ifndef DK_PEER_AUDIO_PAYLOAD_H
#define DK_PEER_AUDIO_PAYLOAD_H

#include <stdint.h>

/* The packed voice of the peer voice host (kind "peer.voice", written by `patchkit pack`,
 * packages/patchkit/src/peer_voice.rs; a patchkit test reads the numbers below from this file).
 * Big-endian words: an 88-byte header and the position-independent ColdFire code, which starts at
 * the first byte after it. Both entry offsets are even bytes inside the code. The desc words are
 * those of the module's dk_machine_desc (<dk/machines/gen/machine.h>).
 *
 * Version 2 adds the sample pool of the voice (SampleStore, peer/pool.h): `pool_entries` records of
 * dk_sample_pool_entry (<dk/sample/pool.h>, 32 bytes each) at byte `pool_offset` inside the state of
 * each voice. The table lies outside the bytes that note_on clears (`pool_offset` is at least
 * state_clear_bytes) and inside the state (`pool_offset + 32 * pool_entries` is at most state_bytes);
 * the offset is a multiple of 4. No pool: both words 0. The voice exports the two words as the
 * global const `<prefix>_pool` (`dk_voice_pool`, <dk/host/sample_store.h>) next to its `<prefix>_desc`;
 * patchkit packs them.
 *
 * Version 3 adds the parameter defaults: eight words (`PEER_VOICE_W_DEFAULT` + n for parameter n), each the
 * parameter's default in the units of the frame's knob words (the value << 8, after MAIN's inversion) or
 * PEER_VOICE_NO_DEFAULT. Neither the peer nor MAIN's voice host uses them: the machine's parameter rows carry the defaults, and the firmware's own
 * machine change applies those to the track like a stock machine's. The install checks them.
 * The voice exports the values as the global const `<prefix>_defaults` (`dk_voice_defaults`, <dk/host/voice_defaults.h>);
 * patchkit packs them. A default is at most 0xffff, a word past n_params is PEER_VOICE_NO_DEFAULT. ABI 2 payloads are
 * refused: the header is 32 bytes longer.
 *
 * Version 4 adds the playhead of the voice: one word, `playhead_offset`, the byte offset inside the state of each voice of a 32-bit word that the voice keeps up to date,
 * or PEER_VOICE_NO_PLAYHEAD for a voice without one. The word is the one layout of `dkrt_abi::playhead::pack` (<dk/host/playhead.h> has the C side): bit 31 active, bits 25 to 28 the
 * slot (the module's own value), bits 0 to 24 the frame, bits 29 and 30 left to the host (it adds the generation of MAIN's selection). The voice stores it in every render in which it sounds and stores 0 when it ends; the offset is a multiple of 4 and the word lies inside the
 * first `state_clear_bytes` bytes of the state, which note_on clears, so a new note never starts from the old word. The voice exports the offset as the global const `<prefix>_playhead`
 * (`dk_voice_playhead`, <dk/host/playhead.h>) next to its `<prefix>_desc`; patchkit packs it. The host copies the word of the selected track into the mailbox once for each frame (wire.h
 * `reserved`), and only while the voice of that track runs.
 * ABI 3 payloads are accepted as voices without a playhead: their header is 88 bytes, the first 22 words of this one, and the code follows it. `peer_voice_header_bytes` gives the
 * header size of an ABI.
 */
enum {
    PEER_VOICE_MAGIC = 0x444b5056, /* DKPV */
    PEER_VOICE_ABI = 4,
    PEER_VOICE_ABI_3 = 3, /* still accepted: a voice without a playhead */
    PEER_VOICE_HEADER_BYTES = 92,
    PEER_VOICE_HEADER_BYTES_ABI_3 = 88,
    PEER_VOICE_W_MAGIC = 0,
    PEER_VOICE_W_ABI = 1,
    PEER_VOICE_W_DEVICE = 2,
    PEER_VOICE_W_MACHINE_KEY = 3,
    PEER_VOICE_W_NOTE_ON = 4,
    PEER_VOICE_W_RENDER = 5,
    PEER_VOICE_W_CONTRACT = 6,
    PEER_VOICE_W_N_PARAMS = 7,
    PEER_VOICE_W_VOICES = 8,
    PEER_VOICE_W_STATE_BYTES = 9,
    PEER_VOICE_W_STATE_CLEAR_BYTES = 10,
    PEER_VOICE_W_CODE_BYTES = 11,
    PEER_VOICE_W_POOL_OFFSET = 12,
    PEER_VOICE_W_POOL_ENTRIES = 13,
    PEER_VOICE_W_DEFAULT = 14, /* eight words */
    PEER_VOICE_DEFAULTS = 8,   /* DK_MAX_PARAMS */
    PEER_VOICE_W_PLAYHEAD_OFFSET = 22,
    PEER_VOICE_WORDS = 23,
};
#define PEER_VOICE_NO_DEFAULT 0xffffffffu
#define PEER_VOICE_NO_PLAYHEAD 0xffffffffu

/* Whether `offset` is a playhead word a voice may declare: none, or a whole word inside the first `clear_bytes` bytes of its state. */
static inline __attribute__((always_inline)) uint32_t peer_voice_playhead_fits(uint32_t offset,
                                                                               uint32_t clear_bytes)
{
    return offset == PEER_VOICE_NO_PLAYHEAD ||
           ((offset & 3) == 0 && offset < clear_bytes && clear_bytes - offset >= 4);
}

/* The header size of a payload of `abi`, 0 for an ABI that is not accepted. */
static inline __attribute__((always_inline)) uint32_t peer_voice_header_bytes(uint32_t abi)
{
    return abi == PEER_VOICE_ABI     ? PEER_VOICE_HEADER_BYTES
           : abi == PEER_VOICE_ABI_3 ? PEER_VOICE_HEADER_BYTES_ABI_3
                                     : 0;
}

/* Word `index` of a staged header. The staging memory holds the 16-bit words as MAIN sent them, so
 * the value does not depend on the byte order of the CPU that reads it. */
static inline __attribute__((always_inline)) uint32_t peer_voice_word(const uint16_t *header,
                                                                      uint32_t index)
{
    return ((uint32_t)header[2 * index] << 16) | header[2 * index + 1];
}

#endif
