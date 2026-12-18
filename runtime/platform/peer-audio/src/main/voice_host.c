#include "voice_host.h"
#include "owner_map.h"
#include "peer_link.h"
#include "sample_store.h"
#include "voice_payload.h"
#include <dk/core/status.h>
#include <dk/machines/gen/machine.h>
#include <dk/sample/pool.h>

/* VoiceHost 1.0 of the peer (see voice_host.h). Every operation is a small state machine (VoiceJob, voice_job.h): a step submits one mailbox command, and a later call polls its
 * ticket. A call returns DK_VH_LOADING until the last step is acknowledged. The payload is copied into the host's copy of its slot by the first install call, so nothing refers to the
 * caller's memory afterwards. Every call first asks PeerLink whether the peer is ready (peer_link.h); a peer that is not ready makes the call answer DK_VH_LOADING until
 * PEER_LINK_WAIT_BLOCKS have passed, then it fails. */

VoiceHostState voice_host_state;

/* Provisional: see PA_VOICE_BUDGET in the device file. */
const dk_voice_host_v1 voice_host_info = {
    .magic = DK_VH_MAGIC,
    .major = DK_VH_MAJOR,
    .minor = DK_VH_MINOR,
    .size = sizeof(dk_voice_host_v1),
    .tracks = PEER_AUDIO_TRACKS,
    .types_max = PEER_AUDIO_VOICE_TYPES,
    .payload_bytes_max = VOICE_HOST_PAYLOAD_MAX,
    .state_bytes_max = VOICE_HOST_STATE_MAX,
    .budget = PA_VOICE_BUDGET,
    .flags = 0, /* the peer plays mono voices */
    .ctx = &voice_host_state,
    .install = voice_host_install,
    .bind = voice_host_bind,
    .retire = voice_host_retire,
    .stats = voice_host_stats,
};

_Static_assert(sizeof(PeerVoiceCounters) == sizeof(dk_voice_stats), "the counters are the stats");
_Static_assert(PEER_AUDIO_VOICE_RANGES == DK_VH_RANGES, "the install carries the machine ranges");
_Static_assert(DK_VH_LOADING == PEER_AUDIO_PENDING, "the transport's pending is LOADING");

static void put16(uint8_t *p, uint16_t v)
{
    p[0] = v >> 8;
    p[1] = v;
}

/* The client's call ends, with its command still in flight or not. */
static void finish(VoiceHostState *h)
{
    if (h->call.op == VH_OP_INSTALL)
        owner_map_cancel(&owner_map); /* an install that ends without its type owns nothing */
    voice_job_finish(&h->call);
}

static int32_t command(VoiceJob *job, uint32_t cmd, uint32_t type, uint32_t generation,
                       uint32_t offset, uint32_t count, const uint8_t *data, uint32_t bytes)
{
    PeerAudioRequest request = {cmd, type, generation, offset, count};
    return voice_job_exchange(job, &request, data, bytes);
}

static void forget_type(VoiceHostState *h, uint32_t type)
{
    sample_store_forget_type(&sample_store_state,
                             type); /* the peer empties the pool of a type it retires */
    h->type_state[type - 1] = VH_FREE;
    h->type_voices[type - 1] = 0;
    h->pool_entries[type - 1] = 0;
    h->pool_offset[type - 1] = 0;
    h->payload_words[type - 1] = 0;
    owner_map_drop(&owner_map, type);
    h->kit[type - 1] = 0;
}

/* The slot that holds machine type `kit` (0: none). */
static uint32_t slot_of(const VoiceHostState *h, uint32_t kit)
{
    for (uint32_t t = 1; t <= PEER_AUDIO_VOICE_TYPES; ++t)
        if (h->kit[t - 1] == kit && h->type_state[t - 1] != VH_FREE)
            return t;
    return 0;
}

/* The commits of an install that the client's job makes and PeerReconcile's does not: the peer re-installed what MAIN already holds. */
static void commit_install(VoiceHostState *h, const VoiceJob *job)
{
    const uint32_t type = job->type;
    if (!job->keep_pool)
        sample_store_forget_type(&sample_store_state,
                                 type); /* the install empties the pool on the peer */
    if (job->words) {
        h->pool_entries[type - 1] = job->target_pool_entries;
        h->pool_offset[type - 1] = job->target_pool_offset;
    }
    h->type_state[type - 1] = job->target_state;
    h->type_voices[type - 1] = job->target_voices;
    h->kit[type - 1] = job->target_kit;
    h->payload_words[type - 1] = job->words;
    for (uint32_t i = 0; i < 2 * PEER_AUDIO_VOICE_RANGES; ++i)
        h->kept_ranges[type - 1][i] = job->ranges[i];
    owner_map_commit(&owner_map);
}

/* The install of `job`, from the step it is at. */
int32_t voice_host_install_steps(VoiceHostState *h, VoiceJob *job)
{
    const uint32_t type = job->type;
    const int client = job == &h->call;
    for (;;) {
        int32_t status;
        switch (job->phase) {
        case PH_RETIRE_OLD:
            /* A parked or silent type that gets code (or a voice that is parked) is retired first; the tracks of its machine type play
             * silence until the new voice is in. */
            status = command(job, PEER_AUDIO_VOICE_RETIRE, type, 0, job->keep_pool, 0, 0, 0);
            if (status != DK_OK)
                return status;
            if (!job->keep_pool) {
                sample_store_forget_type(&sample_store_state, type);
                h->pool_entries[type - 1] = 0;
                h->pool_offset[type - 1] = 0;
            }
            /* the old owner goes; the new one commits with the install */
            owner_map_release(&owner_map, type);
            job->phase = job->words ? PH_WRITE : PH_INSTALL;
            break;
        case PH_WRITE: {
            uint32_t chunk = job->words - job->sent;
            if (chunk > PEER_AUDIO_CHUNK_FRAMES)
                chunk = PEER_AUDIO_CHUNK_FRAMES;
            status = command(job, PEER_AUDIO_VOICE_WRITE, type, job->generation, job->sent, chunk,
                             h->payload[type - 1] + 2 * job->sent, 2 * chunk);
            if (status != DK_OK)
                return status;
            job->sent += chunk;
            if (job->sent == job->words)
                job->phase = PH_INSTALL;
            break;
        }
        case PH_INSTALL: {
            uint8_t ranges[4 * PEER_AUDIO_VOICE_RANGES];
            for (uint32_t i = 0; i < 2 * PEER_AUDIO_VOICE_RANGES; ++i)
                put16(ranges + 2 * i, job->ranges[i]);
            /* offset: bit 0 keeps the pool, bits 8 .. 15 the machine type that selects the voice */
            status = command(job, PEER_AUDIO_VOICE_INSTALL, type, job->generation,
                             job->keep_pool | (uint32_t)job->target_kit << 8, job->words, ranges,
                             sizeof(ranges));
            if (status != DK_OK)
                return status;
            if (client) {
                commit_install(h, job);
                finish(h);
            } else {
                voice_job_finish(job);
            }
            return DK_OK;
        }
        }
    }
}

/* The call in progress ends with a refusal. A type the peer no longer holds is free. */
static void fail(VoiceHostState *h)
{
    uint32_t phase = h->call.phase;
    finish(h);
    if (phase == PH_WRITE || phase == PH_INSTALL)
        forget_type(h, h->call.type);
}

/* PeerLink's answer for a call (peer_link.h): DK_OK to go on, DK_VH_LOADING while the peer is not ready, or the status that ends the call and the one in progress with it. */
static int32_t gate(VoiceHostState *h)
{
    int32_t status = peer_link_acquire();
    if (status == DK_OK)
        return DK_OK;
    if (status == DK_E_BUSY)
        return DK_VH_LOADING;
    if (h->call.op == VH_OP_INSTALL)
        fail(h);
    else
        finish(h);
    return status;
}

static int32_t install_run(VoiceHostState *h)
{
    int32_t status = voice_host_install_steps(h, &h->call);
    if (status != DK_OK && status != DK_VH_LOADING)
        fail(h);
    return status;
}

int32_t voice_host_install(void *ctx, const dk_voice_install *req, uint32_t *type_out)
{
    VoiceHostState *h = ctx;
    if (!h || !req || !type_out)
        return DK_E_FORMAT;
    const uint32_t asked = *type_out;
    int32_t ready = gate(h);
    if (ready != DK_OK) {
        if (h->call.op == VH_OP_NONE)
            *type_out = 0; /* not accepted: no type is held for this call */
        return ready;
    }
    if (h->call.op != VH_OP_NONE) {
        /* The install in progress again: a call with the type it occupies (the host wrote it to
         * `type_out` when it answered LOADING) and a NULL payload. Any other call finds the host
         * busy, also a call that is identical to the one in progress: the host has one staging
         * buffer and only the type tells a continuation from another client's request. Only
         * `retire` of the type gives the install up and frees the buffer. */
        if (h->call.op != VH_OP_INSTALL || req->payload || asked != h->call.target_kit) {
            *type_out = 0; /* not accepted: no type is held for this call */
            return DK_VH_LOADING;
        }
        int32_t status = install_run(h);
        if (status == DK_OK)
            *type_out = h->call.target_kit;
        return status;
    }
    /* The type is the machine type of the frame: the host cannot choose one. */
    if (asked == 0 || asked > 255)
        return DK_E_TYPE_RANGE;
    const int silent = !req->payload && req->payload_bytes == 0;
    if (!silent) {
        int32_t status = voice_payload_check(req);
        if (status != DK_OK)
            return status;
    }
    uint32_t type = slot_of(h, asked); /* the slot that holds the machine type, else a free one */
    if (type == 0) {
        for (uint32_t t = 1; t <= PEER_AUDIO_VOICE_TYPES && !type; ++t)
            if (h->type_state[t - 1] == VH_FREE)
                type = t;
        if (!type)
            return DK_E_NOMEM; /* types_max are installed */
    }
    const uint32_t held = h->type_state[type - 1];
    if (silent && held == VH_SILENT)
        return DK_OK; /* reserved or parked already */
    if (!silent && held == VH_VOICE)
        return DK_E_TYPE_USED; /* only a parked type takes a payload over */
    int32_t owned = owner_map_begin(&owner_map, req->owner, type);
    if (owned != DK_OK)
        return owned;

    /* The pool stays when the owner of the type installs it again (a parked type is taken over, or a voice is parked) and the new voice has the pool the type holds. */
    h->call.keep_pool =
        held != VH_FREE && req->owner != 0 && owner_map.owner[type - 1] == req->owner;
    h->call.target_pool_entries = 0;
    h->call.target_pool_offset = 0;
    if (!silent) {
        h->call.target_pool_entries =
            (uint8_t)voice_payload_word(req->payload, PEER_VOICE_W_POOL_ENTRIES);
        h->call.target_pool_offset = voice_payload_word(req->payload, PEER_VOICE_W_POOL_OFFSET);
        if (h->call.target_pool_entries == 0 ||
            h->call.target_pool_entries != h->pool_entries[type - 1] ||
            h->call.target_pool_offset != h->pool_offset[type - 1])
            h->call.keep_pool = 0;
    }
    h->call.type = (uint8_t)type;
    h->call.target_kit = (uint8_t)asked;
    h->call.phase = held != VH_FREE ? PH_RETIRE_OLD : silent ? PH_INSTALL : PH_WRITE;
    h->generation = h->generation + 1 ? h->generation + 1 : 1;
    h->call.generation = h->generation;
    h->call.have_ticket = 0;
    h->call.sent = 0;
    if (silent) {
        h->call.words = 0; /* no code: the peer installs its silent type */
        h->call.target_state = VH_SILENT;
        h->call.target_voices = PEER_AUDIO_TRACKS;
        for (uint32_t i = 0; i < 2 * PEER_AUDIO_VOICE_RANGES; ++i)
            h->call.ranges[i] = 0;
    } else {
        const uint8_t *p = req->payload;
        for (uint32_t i = 0; i < req->payload_bytes; ++i)
            h->payload[type - 1][i] = p[i];
        h->call.words = req->payload_bytes / 2;
        h->call.target_state = VH_VOICE;
        h->call.target_voices = (uint8_t)voice_payload_word(req->payload, PEER_VOICE_W_VOICES);
        for (uint32_t i = 0; i < PEER_AUDIO_VOICE_RANGES; ++i) {
            h->call.ranges[i] = (uint16_t)req->range_min[i];
            h->call.ranges[PEER_AUDIO_VOICE_RANGES + i] = (uint16_t)req->range_max[i];
        }
    }
    h->call.op = VH_OP_INSTALL;
    int32_t status = install_run(h);
    if (status == DK_OK || status == DK_VH_LOADING)
        *type_out = h->call.target_kit;
    return status;
}

int32_t voice_host_retire(void *ctx, uint32_t kit)
{
    VoiceHostState *h = ctx;
    if (!h)
        return DK_E_FORMAT;
    if (kit == 0 || kit > 255)
        return DK_E_TYPE_RANGE;
    int32_t ready = gate(h);
    if (ready != DK_OK)
        return ready;
    int forced = 0;
    uint32_t type = slot_of(h, kit);
    if (h->call.op == VH_OP_INSTALL && h->call.target_kit == kit) {
        /* The install of the type is given up. A command of it in flight is abandoned (the mailbox
         * is reused only after the peer answered it); the peer may hold staged words of it. */
        type = h->call.type;
        finish(h);
        forced = 1;
    } else if (h->call.op != VH_OP_NONE &&
               !(h->call.op == VH_OP_RETIRE && h->call.target_kit == kit)) {
        return DK_VH_LOADING;
    } else if (h->call.op == VH_OP_RETIRE) {
        type = h->call.type;
    }
    if (h->call.op == VH_OP_NONE) {
        if (type == 0 || (h->type_state[type - 1] == VH_FREE && !forced))
            return DK_E_NOT_FOUND;
        h->call.op = VH_OP_RETIRE;
        h->call.type = (uint8_t)type;
        h->call.target_kit = (uint8_t)kit;
    }
    int32_t status = command(&h->call, PEER_AUDIO_VOICE_RETIRE, type, 0, 0, 0, 0, 0);
    if (status == DK_OK) {
        finish(h);
        forget_type(h, type); /* the peer freed the voice and its states: only now MAIN does */
    } else if (status != DK_VH_LOADING) {
        finish(h);
    }
    return status;
}

/* The peer plays the voice of the machine type that a track's frame names, so no command goes to the peer. The call checks its arguments, answers OK for an installed type (the SHARC
 * host checks it the same way) and for type 0, the stock machine. The parameter defaults of a chosen machine are the firmware's: its machine change reads them from the rows (the reverse maps of `core/rows`). */
int32_t voice_host_bind(void *ctx, uint32_t track, uint32_t kit)
{
    VoiceHostState *h = ctx;
    if (!h)
        return DK_E_FORMAT;
    if (track >= PEER_AUDIO_TRACKS)
        return DK_E_FORMAT;
    if (kit > 255)
        return DK_E_TYPE_RANGE;
    if (kit == 0)
        return DK_OK;
    const uint32_t type = slot_of(h, kit);
    if (type == 0)
        return DK_E_NOT_FOUND;
    if (track >= h->type_voices[type - 1])
        return DK_E_FORMAT;
    return DK_OK;
}

int32_t voice_host_count(void *ctx, uint32_t on, uint32_t overrun_ticks)
{
    VoiceHostState *h = ctx;
    if (!h || on > 1)
        return DK_E_FORMAT;
    int32_t ready = gate(h);
    if (ready != DK_OK)
        return ready;
    if (h->call.op != VH_OP_NONE && !(h->call.op == VH_OP_COUNT && h->call.arg == on))
        return DK_VH_LOADING;
    h->call.op = VH_OP_COUNT;
    h->call.arg = on;
    int32_t status = command(&h->call, PEER_AUDIO_VOICE_COUNT, 0, 0, overrun_ticks, on, 0, 0);
    if (status != DK_VH_LOADING)
        finish(h);
    return status;
}

int32_t voice_host_stats(void *ctx, uint32_t kit, dk_voice_stats *out)
{
    VoiceHostState *h = ctx;
    if (!h || !out)
        return DK_E_FORMAT;
    if (kit == 0 || kit > 255)
        return DK_E_TYPE_RANGE;
    const uint32_t type = slot_of(h, kit);
    if (type == 0)
        return DK_E_NOT_FOUND;
    int32_t ready = gate(h);
    if (ready != DK_OK)
        return ready;
    /* The counters live in the peer's own memory: ask for the block with STATS and read it from the reply (DK_VH_LOADING until the peer has answered). */
    if (h->call.op != VH_OP_NONE && h->call.op != VH_OP_STATS)
        return DK_VH_LOADING;
    h->call.op = VH_OP_STATS;
    int32_t status = command(&h->call, PEER_AUDIO_STATS, 0, 0, 0, 0, 0, 0);
    if (status == DK_OK) {
        PeerAudioStats block;
        if (!peer_audio_reply_words((uint32_t *)&block, sizeof(block) / 4))
            return DK_VH_LOADING; /* the reply was reused: ask again on the next call */
        out->calls = block.type[type - 1].calls;
        out->sum = block.type[type - 1].sum;
        out->max_call = block.type[type - 1].max_call;
        out->max_block = block.type[type - 1].max_block;
        out->overruns = block.type[type - 1].overruns;
        out->faults = block.type[type - 1].faults;
    }
    if (status != DK_VH_LOADING)
        finish(h);
    return status;
}
