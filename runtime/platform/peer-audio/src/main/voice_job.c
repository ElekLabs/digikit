#include "voice_job.h"
#include <dk/core/status.h>
#include <dk/machines/gen/machine.h> /* DK_OK */

int32_t voice_job_exchange(VoiceJob *job, const PeerAudioRequest *request, const uint8_t *data,
                           uint32_t bytes)
{
    if (job->have_ticket) {
        int32_t status = peer_audio_info.poll(job->ticket);
        if (status == PEER_AUDIO_PENDING)
            return PEER_AUDIO_PENDING;
        job->have_ticket = 0;
        if (status == PEER_AUDIO_RESTARTED) {
            /* The peer restarted before PeerReconcile rewound the job: the command is gone, the call asks again. */
            return PEER_AUDIO_PENDING;
        }
        if (status == DK_OK)
            return DK_OK;
        /* The peer says IN_USE for an installed type; every other refusal is a bad command. */
        return status == DK_E_BUSY ? DK_E_TYPE_USED : status;
    }
    int32_t status = peer_audio_info.submit(request, data, bytes, &job->ticket);
    if (status == DK_E_BUSY)
        return PEER_AUDIO_PENDING; /* another client's command, or the peer is not ready */
    if (status != DK_OK)
        return status;
    job->have_ticket = 1;
    return PEER_AUDIO_PENDING;
}

void voice_job_finish(VoiceJob *job)
{
    if (job->have_ticket)
        peer_audio_info.abandon(job->ticket);
    job->have_ticket = 0;
    job->op = VH_OP_NONE;
}

void voice_job_rewind(VoiceJob *job, uint8_t phase_for_install)
{
    if (job->have_ticket)
        peer_audio_info.abandon(job->ticket);
    job->have_ticket = 0;
    if (job->op == VH_OP_INSTALL) {
        job->sent = 0;
        job->phase = phase_for_install;
    }
}
