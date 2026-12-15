#ifndef DK_PEER_AUDIO_VOICE_JOB_H
#define DK_PEER_AUDIO_VOICE_JOB_H

/* VoiceJob: one call of the voice host in progress, as a small state machine over the mailbox. A step submits one command and a later call polls its ticket. The host has two jobs: the
 * client's (`call`: install, retire, stats, count) and PeerReconcile's (`recon`), which re-installs the types the host holds after the peer restarted (voice_reconcile.c). */

#include "transport.h"

enum { VH_OP_NONE = 0, VH_OP_INSTALL, VH_OP_RETIRE, VH_OP_COUNT, VH_OP_STATS };
enum { PH_RETIRE_OLD = 0, PH_WRITE, PH_INSTALL };

typedef struct VoiceJob {
    uint8_t op, phase, have_ticket;
    uint8_t type; /* the peer's slot of the call */
    uint8_t target_kit, target_state, target_voices;
    /* The pool of the type belongs to its owner, not to one install: the job keeps it across the retire and install (the same owner installs again with the same pool geometry) or
     * empties it. */
    uint8_t keep_pool, target_pool_entries;
    uint32_t target_pool_offset;
    uint32_t ticket, arg, generation, words, sent;
    uint16_t ranges[2 * PEER_AUDIO_VOICE_RANGES];
} VoiceJob;

/* One mailbox command of the job: submit it, then poll its ticket on later calls. DK_OK: the peer acknowledged it. PEER_AUDIO_PENDING (DK_VH_LOADING): not yet, or the mailbox is
 * another client's, or the peer is not up. Anything else is the refusal; the call is over. */
int32_t voice_job_exchange(VoiceJob *job, const PeerAudioRequest *request, const uint8_t *data,
                           uint32_t bytes);
/* The job ends, with its command still in flight or not. */
void voice_job_finish(VoiceJob *job);
/* The peer restarted and holds nothing of the job: its ticket is gone and an install starts its commands again from `phase_for_install`. */
void voice_job_rewind(VoiceJob *job, uint8_t phase_for_install);

#endif
