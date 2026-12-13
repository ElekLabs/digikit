#include "transport.h"
#include "pump.h"
#include "peer_link.h"
#include <dk/core/status.h>
#include <stdbool.h>

extern volatile PeerAudioWire *const peer_audio_mailbox;

static uint32_t outstanding;
static uint32_t outstanding_epoch; /* the epoch the outstanding command was sent under (peer_link.h): an answer of another epoch is not an answer */
static uint32_t aged;              /* the answered ticket that the last `peer_audio_service` found unpolled */

/* The two flags the pump (pump.c, in the block interrupt) reads to leave the mailbox to the task. `in_submit`: the task is inside `submit`, which checks and writes the mailbox in several steps.
 * `reply_held`: a poll answered a command whose reply is in the mailbox's pcm[] and the owner has not copied it (`peer_audio_reply_words`). The interrupt preempts the task and never the other
 * way round, so a flag the task sets before it reads or writes is seen by every later interrupt. */
static volatile uint32_t in_submit;
static volatile uint32_t reply_held;

/* The answers of commands whose owner did not poll them. A command stays `outstanding` until its owner polls it, and the mailbox is reused only after that, so an owner that never
 * comes back would block every other client. Instead, the next submit settles an answered command: its status and reply token wait here under its ticket for the owner's poll. The
 * table holds the answers of the owners that may be away at once (the sample store's entries, the voice host); when it is full the oldest answer is dropped, and its owner's poll then
 * finds no such ticket (DK_E_NOT_FOUND). */
enum { DONE_SLOTS = 8 };
typedef struct Done {
    uint32_t ticket; /* 0: empty */
    int32_t status;
    uint32_t token;
    uint32_t epoch;
} Done;
static Done done[DONE_SLOTS];
static uint32_t done_next;
static uint32_t reply_token;
static bool
    reply_in_mailbox; /* the last poll answered from the mailbox itself, so its pcm[] still holds the reply */

/* The status a poll gives for the result word the peer answered. */
static int32_t status_of(int32_t result)
{
    switch (result) {
    case PEER_AUDIO_OK:
        return 0;
    case PEER_AUDIO_IN_USE:
        return DK_E_BUSY;
    case PEER_AUDIO_NO_SPACE:
        return DK_E_NOMEM;
    default:
        return DK_E_FORMAT;
    }
}

/* The outstanding command was answered but its owner has not polled: keep the answer for it and free the mailbox. */
static void settle(volatile PeerAudioWire *wire)
{
    if (!outstanding || wire->response != outstanding)
        return;
    Done *slot = &done[done_next++ % DONE_SLOTS];
    slot->ticket = outstanding;
    slot->status = status_of(wire->result);
    slot->token = wire->generation;
    slot->epoch = outstanding_epoch;
    outstanding = 0;
}

/* What was sent or answered under another epoch is gone: the peer that would answer it has restarted. */
static void drop_dead_epoch(void)
{
    uint32_t epoch = peer_link_epoch();
    if (outstanding && outstanding_epoch != epoch)
        outstanding = 0;
    for (uint32_t i = 0; i < DONE_SLOTS; ++i)
        if (done[i].ticket && done[i].epoch != epoch)
            done[i].ticket = 0;
}

/* Write the command words and then `request`, which hands the mailbox to the peer. Returns the sequence number. */
static uint32_t post(volatile PeerAudioWire *wire, const PeerAudioRequest *request)
{
    uint32_t seq = wire->request + 1;
    if (!seq)
        seq = 1;
    wire->command = request->command;
    wire->bank = request->bank;
    wire->generation = request->generation;
    wire->offset = request->offset;
    wire->count = request->count;
    wire->request = seq;
    return seq;
}

/* The task's submit; the mailbox is the task's alone while `in_submit` is set (the pump stays out). */
static int32_t submit_locked(const PeerAudioRequest *request, const uint8_t *data, uint32_t bytes,
                             uint32_t *ticket)
{
    volatile PeerAudioWire *wire = peer_audio_mailbox;
    int32_t ready = peer_link_admit();
    if (ready != 0)
        return ready;
    drop_dead_epoch();
    settle(wire);
    if (outstanding || wire->request != wire->response)
        return DK_E_BUSY;
    if (request->command < PEER_AUDIO_WRITE_RENDERER || request->command > PEER_AUDIO_STATS)
        return DK_E_FORMAT;
    /* A command about an entry waits for the chunks of that entry that the pump still holds: they were queued before it. */
    if (request->command >= PEER_AUDIO_POOL_RESERVE && request->command <= PEER_AUDIO_POOL_CLEAR &&
        pump_holds(request->bank))
        return DK_E_BUSY;
    reply_held = 0;

    /* The data words go into pcm[]: a renderer, voice or pool chunk as many as
     * `count`, the install of a voice the 16 range words (`count` is then the words of the voice). */
    uint32_t words = 0;
    switch (request->command) {
    case PEER_AUDIO_WRITE_RENDERER:
    case PEER_AUDIO_VOICE_WRITE:
    case PEER_AUDIO_POOL_WRITE:
        words = request->count;
        if (!data || !words || words > PEER_AUDIO_CHUNK_FRAMES || bytes != words * 2)
            return DK_E_FORMAT;
        break;
    case PEER_AUDIO_VOICE_INSTALL:
        words = 2 * PEER_AUDIO_VOICE_RANGES;
        if (!data || bytes != words * 2)
            return DK_E_FORMAT;
        break;
    default:
        if (bytes)
            return DK_E_FORMAT;
        break;
    }
    for (uint32_t i = 0; i < words; ++i)
        wire->pcm[i] = (int16_t)((uint16_t)data[2 * i] << 8 | data[2 * i + 1]);

    uint32_t seq = post(wire, request);
    outstanding = seq;
    outstanding_epoch = peer_link_epoch();
    *ticket = seq;
    return 0;
}

static int32_t submit(const PeerAudioRequest *request, const uint8_t *data, uint32_t bytes,
                      uint32_t *ticket)
{
    in_submit = 1;
    int32_t status = submit_locked(request, data, bytes, ticket);
    in_submit = 0;
    return status;
}

bool peer_audio_send_chunk(const PeerAudioRequest *request, const int16_t *words)
{
    volatile PeerAudioWire *wire = peer_audio_mailbox;
    if (in_submit || outstanding || reply_held || !peer_link_running() ||
        wire->request != wire->response)
        return false;
    volatile uint32_t *to = (volatile uint32_t *)wire->pcm;
    const uint32_t *from = (const uint32_t *)words;
    uint32_t pairs =
        (request->count + 1) / 2; /* the chunk buffer is word aligned and padded to whole words */
    for (uint32_t i = 0; i < pairs; ++i)
        to[i] = from[i];
    post(wire, request);
    return true;
}

static int32_t poll(uint32_t ticket)
{
    volatile PeerAudioWire *wire = peer_audio_mailbox;
    for (uint32_t i = 0; i < DONE_SLOTS; ++i) {
        if (ticket && done[i].ticket == ticket) {
            done[i].ticket = 0;
            if (done[i].epoch != peer_link_epoch())
                return PEER_AUDIO_RESTARTED;
            reply_token = done[i].token;
            reply_in_mailbox = false;
            return done[i].status;
        }
    }
    if (!outstanding || outstanding != ticket)
        return DK_E_NOT_FOUND;
    if (outstanding_epoch != peer_link_epoch()) {
        outstanding = 0;
        return PEER_AUDIO_RESTARTED;
    }
    if (wire->response != ticket)
        return PEER_AUDIO_PENDING;
    reply_token = wire->generation;
    reply_in_mailbox = true;
    /* the reply of STATS is read from pcm[] after this call: keep the pump out until it is copied */
    reply_held = wire->command == PEER_AUDIO_STATS;
    int32_t status = status_of(wire->result);
    outstanding = 0; /* from here the pump may post, and the peer may write the reply words again */
    return status;
}

uint32_t peer_audio_reply_token(void)
{
    return reply_token;
}

bool peer_audio_reply_words(uint32_t *out, uint32_t words)
{
    if (!reply_in_mailbox || words > PEER_AUDIO_CHUNK_FRAMES / 2) {
        reply_held = 0;
        return false;
    }
    volatile const uint32_t *from = (volatile const uint32_t *)peer_audio_mailbox->pcm;
    for (uint32_t i = 0; i < words; ++i)
        out[i] = from[i];
    reply_held = 0;
    return true;
}

void peer_audio_service(void)
{
    volatile PeerAudioWire *wire = peer_audio_mailbox;
    /* A reply is read in the call that polled it, and this runs between calls: nobody holds one now. */
    reply_held = 0;
    drop_dead_epoch();
    /* An answered command whose owner did not poll within a pass is settled for it, so the mailbox and the pump are not left to an owner that never comes back. The ticket that is
     * still the same one on the next pass is the owner's to claim from the done table. */
    if (!outstanding || wire->response != outstanding) {
        aged = 0;
        return;
    }
    if (aged != outstanding) {
        aged = outstanding;
        return;
    }
    settle(wire);
    aged = 0;
}

static void abandon(uint32_t ticket)
{
    for (uint32_t i = 0; i < DONE_SLOTS; ++i)
        if (ticket && done[i].ticket == ticket)
            done[i].ticket = 0;
    if (outstanding == ticket)
        outstanding = 0;
}

const PeerAudioInfo peer_audio_info = {
    .magic = PEER_AUDIO_INFO_MAGIC,
    .version = PEER_AUDIO_INFO_VERSION,
    .chunk_words = PEER_AUDIO_CHUNK_FRAMES,
    .renderer_bytes = PEER_AUDIO_RENDERER_WORDS * sizeof(uint16_t),
    .tracks = PEER_AUDIO_TRACKS,
    .submit = submit,
    .poll = poll,
    .abandon = abandon,
};
