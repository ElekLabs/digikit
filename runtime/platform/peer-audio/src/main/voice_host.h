#ifndef DK_PEER_AUDIO_VOICE_HOST_H
#define DK_PEER_AUDIO_VOICE_HOST_H

/* The MAIN side of the peer voice host: VoiceHost 1.0 (<dk/host/voice_host.h>) over the mailbox of
 * transport.c. The calls run in the UI task, never block and share the one mailbox with the
 * samples traffic: while another client's command is in flight (or the peer has not answered the
 * host's own), a call answers DK_VH_LOADING. */

#include <dk/host/voice_host.h>
#include "transport.h"
#include "voice_job.h"
#include "../peer/payload.h"

enum {
    /* The peer's slot of a voice type holds the packed voice, then the states of its voices. */
    VOICE_HOST_PAYLOAD_MAX = PEER_VOICE_HEADER_BYTES + PA_VOICE_CODE_BYTES,
    VOICE_HOST_STATE_OFFSET = (VOICE_HOST_PAYLOAD_MAX + 15) & ~15,
    VOICE_HOST_STATE_MAX = PA_VOICE_STRIDE - VOICE_HOST_STATE_OFFSET,
};

enum { VH_FREE = 0, VH_SILENT = 1, VH_VOICE = 2 }; /* what a type holds */

typedef struct VoiceHostState {
    /* What the peer holds, as MAIN knows it (and re-applies when the peer restarts, voice_reconcile.c). */
    uint8_t type_state[PEER_AUDIO_VOICE_TYPES];
    uint8_t type_voices[PEER_AUDIO_VOICE_TYPES];
    /* The type of the API is the machine type (the kit's type id, 1 .. 255) that the track's frame carries; a slot is the peer's own number of an installed voice (1 .. PEER_AUDIO_VOICE_TYPES). */
    uint8_t kit[PEER_AUDIO_VOICE_TYPES]; /* the machine type of each slot (0: free) */
    /* `pool_*` is the geometry of the pool each type holds on the peer (installed or kept). */
    uint8_t pool_entries[PEER_AUDIO_VOICE_TYPES];
    uint32_t pool_offset[PEER_AUDIO_VOICE_TYPES];
    /* The host-owned copy of each slot's packed voice and ranges: the staging of the install and, once installed, what a restart of the peer installs again. */
    uint32_t payload_words[PEER_AUDIO_VOICE_TYPES];
    uint16_t kept_ranges[PEER_AUDIO_VOICE_TYPES][2 * PEER_AUDIO_VOICE_RANGES];
    uint8_t payload[PEER_AUDIO_VOICE_TYPES][VOICE_HOST_PAYLOAD_MAX];
    VoiceJob call;      /* the client's call in progress */
    VoiceJob recon;     /* PeerReconcile's re-install in progress */
    uint8_t recon_next; /* the next slot (1 ..) to re-install; 0: no reconcile running */
    uint32_t generation;
} VoiceHostState;

extern const dk_voice_host_v1 voice_host_info;
extern VoiceHostState voice_host_state;

/* The operations of the table (ctx is a VoiceHostState). */
int32_t voice_host_install(void *ctx, const dk_voice_install *req, uint32_t *type_out);
int32_t voice_host_bind(void *ctx, uint32_t track, uint32_t type);
int32_t voice_host_retire(void *ctx, uint32_t type);
int32_t voice_host_stats(void *ctx, uint32_t type, dk_voice_stats *out);
/* Counting on or off (the counters are cleared when it starts) and the overrun threshold in peer
 * timer ticks for the voices of one type in one frame (0: none). The entry of the debug module. */
int32_t voice_host_count(void *ctx, uint32_t on, uint32_t overrun_ticks);

/* The steps of an install of `job` (the client's or PeerReconcile's): DK_OK when the peer installed the type, DK_VH_LOADING, or the refusal. Only the client's job changes what the host
 * holds (voice_host.c); PeerReconcile re-applies what it holds. */
int32_t voice_host_install_steps(VoiceHostState *h, VoiceJob *job);
/* PeerReconcile (peer_reconcile.h): after the peer restarted, rewind the calls in flight and re-install every held type, one `step` call after another until it answers DK_OK. */
void voice_host_reconcile_begin(VoiceHostState *h);
int32_t voice_host_reconcile_step(VoiceHostState *h);

#endif
