#include "transport.h"
#include "pump.h"
#include <dk/core/status.h>
#include <stdbool.h>

extern volatile PeerAudioWire *const peer_audio_mailbox;

static uint32_t outstanding;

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
} Done;
static Done done[DONE_SLOTS];
static uint32_t done_next;
static uint32_t reply_token;
static bool
    reply_in_mailbox; /* the last poll answered from the mailbox itself, so its pcm[] still holds the reply */

static int32_t check_version(volatile PeerAudioWire *wire)
{
    uint32_t version = wire->version;
    if (version == PEER_AUDIO_V8)
        return 0;
    /* Only another version of this protocol is incompatible. A window that is not ours yet (0, the stock fill, a test pattern, or the peer restarting) is not started: the
     * caller tries again. */
    return (version & PEER_AUDIO_MAGIC_MASK) == PEER_AUDIO_MAGIC ? DK_E_CONTRACT : DK_E_BUSY;
}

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
    if (!outstanding || wire->version != PEER_AUDIO_V8 || wire->response != outstanding)
        return;
    Done *slot = &done[done_next++ % DONE_SLOTS];
    slot->ticket = outstanding;
    slot->status = status_of(wire->result);
    slot->token = wire->generation;
    outstanding = 0;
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
    int32_t ready = check_version(wire);
    if (ready != 0)
        return ready;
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
    if (in_submit || outstanding || reply_held || wire->version != PEER_AUDIO_V8 ||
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

void peer_audio_settle_idle(void)
{
    volatile PeerAudioWire *wire = peer_audio_mailbox;
    in_submit = 1;
    if (outstanding && wire->version != PEER_AUDIO_V8)
        outstanding = 0; /* the peer restarted: the command is gone, its owner's poll finds nothing */
    settle(wire);
    reply_held = 0;
    reply_in_mailbox = false;
    in_submit = 0;
}

static int32_t poll(uint32_t ticket)
{
    volatile PeerAudioWire *wire = peer_audio_mailbox;
    for (uint32_t i = 0; i < DONE_SLOTS; ++i) {
        if (ticket && done[i].ticket == ticket) {
            done[i].ticket = 0;
            reply_token = done[i].token;
            reply_in_mailbox = false;
            return done[i].status;
        }
    }
    if (!outstanding || outstanding != ticket)
        return DK_E_NOT_FOUND;
    if (wire->version != PEER_AUDIO_V8) {
        outstanding = 0;
        return PEER_AUDIO_RESTARTED;
    }
    if (wire->response != ticket)
        return PEER_AUDIO_PENDING;
    reply_token = wire->generation;
    reply_in_mailbox = true;
    /* the reply of STATS is read from pcm[] after this call: keep the pump out until it is copied */
    int32_t status = status_of(wire->result);
    /* a refused command has no reply to copy, and its owner does not ask for one */
    reply_held = status == 0 && wire->command == PEER_AUDIO_STATS;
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
