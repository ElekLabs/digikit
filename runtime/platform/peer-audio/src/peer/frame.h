#ifndef DK_PEER_AUDIO_FRAME_H
#define DK_PEER_AUDIO_FRAME_H

#include "../wire.h"
#include "host.h"
#include "renderer.h"

typedef struct PeerAudioState {
    uint32_t ready;
    PeerRenderer renderer;
    PeerVoiceHost voices;
    PeerPool pool;
    PeerAudioStats stats; /* the voice counters: the peer's own, MAIN reads them with STATS */
} PeerAudioState;

_Static_assert(sizeof(PeerAudioState) <= PA_STATE_BYTES,
               "peer audio state fits its DDR reservation");

/* The peer's frame hook, called after the stock machine stage, before the stock filter and amp. It takes the mailbox command, if any, and
 * lets the voice host play the bound tracks. The pointers are the layout constants (build/gen/layout.h):
 * `stock` the peer's copy of the MAIN-to-peer frame, `timer` the
 * counter, `arena` the voice arena, `events` the peer event record area (wire.h; the frame hook writes the boot steps 5 and 6 and the guard's ring records). `pcm` is the PCM memory: the sample pool's heap (pool.h). `records` is the
 * stock machine stage's second argument, the per-voice records that the stock gain stage reads next; `amps` the stock amp's state of the eight voices (PA_AMP_STATE). */
void peer_audio_frame(volatile PeerAudioWire *wire, PeerAudioState *state, int32_t *output,
                      int16_t pcm[PEER_AUDIO_HEAP_BYTES / 2], PeerRendererSlots *slots,
                      const PeerFrame *stock, volatile const uint32_t *timer, uint8_t *arena,
                      PeerRecord *records, const PeerAmp *amps, volatile PeerAudioEvents *events);

#endif
