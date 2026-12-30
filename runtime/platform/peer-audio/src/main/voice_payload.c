#include "voice_payload.h"
#include "voice_host.h"
#include <dk/core/status.h>
#include <dk/machines/gen/machine.h>
#include <dk/sample/pool.h>

uint32_t voice_payload_word(const uint8_t *payload, uint32_t index)
{
    const uint8_t *p = payload + 4 * index;
    return (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3];
}

/* The checks of a payload that MAIN can make: the header of peer/payload.h, and the host's limits.
 * The header is the only description of the voice. DK_E_FORMAT for a bad payload, DK_E_NOMEM for one
 * that does not fit. */
int32_t voice_payload_check(const dk_voice_install *req)
{
    const uint8_t *p = (const uint8_t *)req->payload;
    uint32_t bytes = req->payload_bytes;
    if (!p || bytes < PEER_VOICE_HEADER_BYTES_ABI_3 + 2 || (bytes & 1) ||
        voice_payload_word(p, PEER_VOICE_W_MAGIC) != PEER_VOICE_MAGIC)
        return DK_E_FORMAT;
    /* ABI 3 (no playhead) and ABI 4 both install: the header size says where the code starts. */
    uint32_t abi = voice_payload_word(p, PEER_VOICE_W_ABI);
    uint32_t header_bytes = peer_voice_header_bytes(abi);
    if (header_bytes == 0 || bytes < header_bytes + 2 ||
        voice_payload_word(p, PEER_VOICE_W_DEVICE) != PA_DEVICE_ID)
        return DK_E_FORMAT;
    uint32_t playhead_offset = abi == PEER_VOICE_ABI
                                   ? voice_payload_word(p, PEER_VOICE_W_PLAYHEAD_OFFSET)
                                   : PEER_VOICE_NO_PLAYHEAD;
    uint32_t code_bytes = voice_payload_word(p, PEER_VOICE_W_CODE_BYTES);
    uint32_t note_on = voice_payload_word(p, PEER_VOICE_W_NOTE_ON);
    uint32_t render = voice_payload_word(p, PEER_VOICE_W_RENDER);
    uint32_t contract = voice_payload_word(p, PEER_VOICE_W_CONTRACT);
    uint32_t voices = voice_payload_word(p, PEER_VOICE_W_VOICES);
    uint32_t state_bytes = voice_payload_word(p, PEER_VOICE_W_STATE_BYTES);
    uint32_t clear_bytes = voice_payload_word(p, PEER_VOICE_W_STATE_CLEAR_BYTES);
    uint32_t pool_offset = voice_payload_word(p, PEER_VOICE_W_POOL_OFFSET);
    uint32_t pool_entries = voice_payload_word(p, PEER_VOICE_W_POOL_ENTRIES);
    uint32_t n_params = voice_payload_word(p, PEER_VOICE_W_N_PARAMS);
    /* The pool table lies in the state, after the bytes that note_on clears, in whole words. */
    if (pool_entries > PEER_AUDIO_POOL_ENTRIES || (pool_offset & 3) ||
        (pool_entries == 0 && pool_offset != 0) ||
        (pool_entries != 0 &&
         (pool_offset < clear_bytes || pool_offset > state_bytes ||
          pool_entries * sizeof(dk_sample_pool_entry) > state_bytes - pool_offset)))
        return DK_E_FORMAT;
    if (code_bytes < 2 || (code_bytes & 1) || bytes != header_bytes + code_bytes ||
        note_on >= code_bytes || render >= code_bytes || ((note_on | render) & 1) ||
        (contract & 0xff) != DK_MACHINE_V1 || (contract & DK_MACHINE_STEREO) ||
        (contract & ~(0xffu | DK_MACHINE_GATE)) || n_params > DK_MAX_PARAMS || (state_bytes & 3) ||
        clear_bytes > state_bytes || voices < 1)
        return DK_E_FORMAT;
    if (!peer_voice_playhead_fits(playhead_offset, clear_bytes))
        return DK_E_FORMAT;
    for (uint32_t i = 0; i < PEER_VOICE_DEFAULTS; ++i) {
        uint32_t d = voice_payload_word(p, PEER_VOICE_W_DEFAULT + i);
        if (d != PEER_VOICE_NO_DEFAULT && (d > 0xffffu || i >= n_params))
            return DK_E_FORMAT;
    }
    for (uint32_t i = 0; i < DK_VH_RANGES; ++i)
        if (req->range_min[i] < 0 || req->range_max[i] > 0xffff ||
            req->range_min[i] > req->range_max[i])
            return DK_E_FORMAT;
    if (bytes > VOICE_HOST_PAYLOAD_MAX || voices > PEER_AUDIO_TRACKS ||
        state_bytes > VOICE_HOST_STATE_MAX ||
        (uint64_t)voices * state_bytes > VOICE_HOST_STATE_MAX ||
        (uint64_t)req->cost * voices > PA_VOICE_BUDGET)
        return DK_E_NOMEM;
    return DK_OK;
}
