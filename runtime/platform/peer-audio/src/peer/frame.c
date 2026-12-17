#include "frame.h"
#include "events.h"
#include "host_body.h"

/* The mailbox commands that stage renderer code, then the voice host and the sample pool. */
static inline __attribute__((always_inline)) int32_t command(volatile PeerAudioWire *wire,
                                                             PeerAudioState *state,
                                                             int16_t pcm[PEER_AUDIO_HEAP_BYTES / 2],
                                                             PeerRendererSlots *slots,
                                                             uint8_t *arena)
{
    volatile PeerAudioStats *stats = &state->stats;
    uint32_t op = wire->command;
    if (op >= PEER_AUDIO_VOICE_WRITE && op <= PEER_AUDIO_VOICE_COUNT)
        return peer_voice_command(&state->voices, &state->pool, wire, arena, (uint8_t *)pcm, stats);
    if (op >= PEER_AUDIO_POOL_RESERVE && op <= PEER_AUDIO_POOL_FREE)
        return peer_pool_command(&state->voices, &state->pool, wire, arena, (uint8_t *)pcm);
    if (op == PEER_AUDIO_STATS) {
        volatile const uint32_t *from = (volatile const uint32_t *)stats;
        volatile uint32_t *to = (volatile uint32_t *)wire->pcm;
        for (uint32_t i = 0; i < sizeof(PeerAudioStats) / 4; ++i)
            to[i] = from[i];
        return PEER_AUDIO_OK;
    }
    if (op == PEER_AUDIO_WRITE_RENDERER)
        return renderer_write(&state->renderer, slots, wire);
    if (op == PEER_AUDIO_ACTIVATE_RENDERER)
        return renderer_activate(&state->renderer, slots, wire);
    if (op == PEER_AUDIO_RETIRE_RENDERER) {
        if (!state->renderer.active || wire->generation != state->renderer.last_generation)
            return PEER_AUDIO_INVALID;
        state->renderer.active = 0;
        state->renderer.staged_generation = 0;
        state->renderer.staged_words = 0;
        return PEER_AUDIO_OK;
    }
    return PEER_AUDIO_INVALID;
}

/* The image loader copies this section to peer DDR. This entry has no absolute code or data
 * references. Its arguments provide all the memory it needs. */
void PEER_TEXT peer_audio_frame(volatile PeerAudioWire *wire, PeerAudioState *state,
                                int32_t *output, int16_t pcm[PEER_AUDIO_HEAP_BYTES / 2],
                                PeerRendererSlots *slots, const PeerFrame *stock,
                                volatile const uint32_t *timer, uint8_t *arena, PeerRecord *records,
                                const PeerAmp *amps, volatile PeerAudioEvents *events)
{
    state->voices.events = events;
    if (!state->ready) {
        peer_boot_step(events, PEER_STEP_FIRST_RENDER, (uint32_t)(uintptr_t)wire);
        wire->request = 0;
        wire->response = 0;
        wire->heartbeat = 0;
        wire->playhead_select = 0;
        wire->playhead = 0;
        wire->voice_types = 0;
        wire->voice_starts = 0;
        wire->renderer_generation = 0;
        /* The epoch goes in before the version word: a reader that sees the version sees the epoch of this boot (the events generation, which entry.s counts up at each boot). */
        wire->epoch = events->generation;
        wire->version = PEER_AUDIO_V10;
        state->ready = 1;
        peer_boot_step(events, PEER_STEP_READY, wire->version);
    }
    wire->heartbeat = wire->heartbeat + 1; /* MAIN's PeerLink reads it as the proof of life */
    uint32_t request = wire->request;
    uint32_t response = wire->response;
    if (request != response)
        wire->result = command(wire, state, pcm, slots, arena);

    peer_voice_frame(&state->voices, wire, stock, output, records, arena, amps, &state->stats,
                     timer);
    peer_pool_commit(&state->voices, &state->pool, arena, (const uint8_t *)pcm);

    if (request != response) {
        wire->renderer_generation = state->renderer.active ? state->renderer.last_generation : 0;
        wire->response = request;
    }
}
