#include "voice_host.h"
#include <dk/core/status.h>
#include <dk/machines/gen/machine.h> /* DK_OK */

/* PeerReconcile's side of the voice host (peer_reconcile.h): a peer that started again holds no voice, so every type the host holds is installed again from the payload and ranges the
 * host kept, in slot order, one after another, with the same steps as an install (`voice_host_install_steps`) on a job of its own: the call of a client that was in flight goes on
 * after it. The install is idempotent for the host: it changes nothing MAIN holds, and the pool of each type stays as the sample store left it (`keep_pool`). */

void voice_host_reconcile_begin(VoiceHostState *h)
{
    VoiceJob *call = &h->call;
    if (call->op != VH_OP_NONE) {
        /* A held type that the call replaces is installed again by the reconcile, so the call retires it again first. */
        uint8_t held = call->op == VH_OP_INSTALL && h->type_state[call->type - 1] != VH_FREE;
        voice_job_rewind(call, held ? PH_RETIRE_OLD : call->words ? PH_WRITE : PH_INSTALL);
    }
    voice_job_finish(&h->recon);
    h->recon_next = 1;
}

/* The job that installs slot `type` again from what the host holds. */
static void start(VoiceHostState *h, uint32_t type)
{
    VoiceJob *job = &h->recon;
    job->op = VH_OP_INSTALL;
    job->type = (uint8_t)type;
    job->target_kit = h->kit[type - 1];
    job->target_state = h->type_state[type - 1];
    job->target_voices = h->type_voices[type - 1];
    job->keep_pool = 1; /* the sample store decides what the pool holds */
    job->target_pool_entries = h->pool_entries[type - 1];
    job->target_pool_offset = h->pool_offset[type - 1];
    job->words = h->payload_words[type - 1];
    job->sent = 0;
    job->phase = job->words ? PH_WRITE : PH_INSTALL;
    job->have_ticket = 0;
    h->generation = h->generation + 1 ? h->generation + 1 : 1;
    job->generation = h->generation;
    for (uint32_t i = 0; i < 2 * PEER_AUDIO_VOICE_RANGES; ++i)
        job->ranges[i] = h->kept_ranges[type - 1][i];
}

int32_t voice_host_reconcile_step(VoiceHostState *h)
{
    while (h->recon_next && h->recon_next <= PEER_AUDIO_VOICE_TYPES) {
        const uint32_t type = h->recon_next;
        if (h->type_state[type - 1] == VH_FREE) {
            ++h->recon_next;
            continue;
        }
        if (h->recon.op == VH_OP_NONE)
            start(h, type);
        int32_t status = voice_host_install_steps(h, &h->recon);
        if (status == DK_OK) {
            ++h->recon_next;
            continue;
        }
        if (status != DK_VH_LOADING)
            voice_job_finish(&h->recon);
        return status;
    }
    h->recon_next = 0;
    return DK_OK;
}
