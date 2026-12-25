#include "../src/main/owner_map.h"
#include "../src/main/pump.h"
#include "../src/main/sample_store.h"
#include "../src/main/voice_host.h"
#include <dk/core/status.h>
#include <dk/machines/gen/machine.h> /* DK_OK, DK_MACHINE_V1 */
#include <assert.h>
#include <string.h>

/* Host test of the voice host's reconcile (voice_reconcile.c): after the peer restarted, every type the host holds is installed again, once, from the payload and ranges it kept; a call
 * in flight starts again after that; the gate of PeerLink holds the calls back or fails them. The transport is a fake that answers every command at the next call. */

typedef struct Logged {
    uint32_t command, bank, generation, offset, count, bytes;
    uint8_t data[512];
} Logged;

static Logged log_[64];
static unsigned logged, abandons;
static uint32_t outstanding, next_ticket = 100;
static int32_t reply; /* what the peer answers to the next command */

static int32_t fake_submit(const PeerAudioRequest *r, const uint8_t *data, uint32_t bytes,
                           uint32_t *ticket)
{
    assert(!outstanding);
    Logged *l = &log_[logged++];
    l->command = r->command;
    l->bank = r->bank;
    l->generation = r->generation;
    l->offset = r->offset;
    l->count = r->count;
    l->bytes = bytes;
    assert(bytes <= sizeof(l->data));
    if (bytes)
        memcpy(l->data, data, bytes);
    outstanding = *ticket = next_ticket++;
    return DK_OK;
}

static int32_t fake_poll(uint32_t ticket)
{
    if (ticket != outstanding)
        return DK_E_NOT_FOUND;
    outstanding = 0;
    return reply;
}

static void fake_abandon(uint32_t ticket)
{
    ++abandons;
    if (ticket == outstanding)
        outstanding = 0; /* the peer answers it at once */
}

const PeerAudioInfo peer_audio_info = {
    .magic = PEER_AUDIO_INFO_MAGIC,
    .version = PEER_AUDIO_INFO_VERSION,
    .chunk_words = PEER_AUDIO_CHUNK_FRAMES,
    .tracks = PEER_AUDIO_TRACKS,
    .submit = fake_submit,
    .poll = fake_poll,
    .abandon = fake_abandon,
};
bool peer_audio_send_chunk(const PeerAudioRequest *r, const int16_t *w)
{
    (void)r;
    (void)w;
    return false;
}
uint32_t peer_audio_reply_token(void)
{
    return 0;
}
bool peer_audio_reply_words(uint32_t *out, uint32_t words)
{
    (void)out;
    (void)words;
    return false;
}

static int32_t link_status;
int32_t peer_link_acquire(void)
{
    return link_status;
}
uint32_t peer_link_ready_epoch(void)
{
    return 42;
}

static void put32(uint8_t *p, uint32_t v)
{
    p[0] = v >> 24;
    p[1] = v >> 16;
    p[2] = v >> 8;
    p[3] = v;
}

/* A packed voice: the header of peer/payload.h and four bytes of code. `tag` marks the code so that the copies can be told apart. */
typedef struct Voice {
    uint8_t bytes[PEER_VOICE_HEADER_BYTES + 4];
    dk_voice_install req;
} Voice;

static void make_voice(Voice *v, uint8_t tag)
{
    memset(v, 0, sizeof(*v));
    uint8_t *p = v->bytes;
    put32(p + 4 * PEER_VOICE_W_MAGIC, PEER_VOICE_MAGIC);
    put32(p + 4 * PEER_VOICE_W_ABI, PEER_VOICE_ABI);
    put32(p + 4 * PEER_VOICE_W_DEVICE, PA_DEVICE_ID);
    put32(p + 4 * PEER_VOICE_W_NOTE_ON, 0);
    put32(p + 4 * PEER_VOICE_W_RENDER, 2);
    put32(p + 4 * PEER_VOICE_W_CONTRACT, DK_MACHINE_V1);
    put32(p + 4 * PEER_VOICE_W_VOICES, 2);
    put32(p + 4 * PEER_VOICE_W_STATE_BYTES, 16);
    put32(p + 4 * PEER_VOICE_W_CODE_BYTES, 4);
    put32(p + 4 * PEER_VOICE_W_PLAYHEAD_OFFSET, PEER_VOICE_NO_PLAYHEAD);
    for (unsigned i = 0; i < PEER_VOICE_DEFAULTS; ++i)
        put32(p + 4 * (PEER_VOICE_W_DEFAULT + i), PEER_VOICE_NO_DEFAULT);
    p[PEER_VOICE_HEADER_BYTES + 2] = tag;
    v->req.payload = p;
    v->req.payload_bytes = sizeof(v->bytes);
    for (unsigned i = 0; i < DK_VH_RANGES; ++i) {
        v->req.range_min[i] = (int32_t)i;
        v->req.range_max[i] = 100 + (int32_t)i;
    }
}

static dk_voice_install silent_req; /* no payload: the silent voice, or a continuation */

static void reset(void)
{
    memset(&voice_host_state, 0, sizeof(voice_host_state));
    memset(&owner_map, 0, sizeof(owner_map));
    memset(&sample_store_state, 0, sizeof(sample_store_state));
    memset(log_, 0, sizeof(log_));
    logged = abandons = 0;
    outstanding = 0;
    reply = DK_OK;
    link_status = DK_OK;
}

static int32_t install_until_done(const dk_voice_install *req, uint32_t kit)
{
    uint32_t type = kit;
    int32_t status = voice_host_install(&voice_host_state, req, &type);
    for (unsigned i = 0; i < 20 && status == DK_VH_LOADING; ++i) {
        type = kit;
        status = voice_host_install(&voice_host_state, &silent_req, &type);
    }
    return status;
}

/* The steps of the reconcile until it answers something other than LOADING. */
static int32_t reconcile_until_done(void)
{
    int32_t status = voice_host_reconcile_step(&voice_host_state);
    for (unsigned i = 0; i < 40 && status == DK_VH_LOADING; ++i)
        status = voice_host_reconcile_step(&voice_host_state);
    return status;
}

static void two_types(Voice *a, Voice *b)
{
    reset();
    make_voice(a, 0x11);
    make_voice(b, 0x22);
    assert(install_until_done(&silent_req, 5) == DK_OK); /* the silent voice of machine 5 */
    assert(install_until_done(&b->req, 9) == DK_OK);
    assert(voice_host_state.kit[0] == 5 && voice_host_state.kit[1] == 9);
    (void)a;
}

static void test_every_held_type_is_installed_again_once_from_what_the_host_kept(void)
{
    Voice a, b;
    two_types(&a, &b);
    unsigned before = logged;
    voice_host_reconcile_begin(&voice_host_state);
    assert(reconcile_until_done() == DK_OK);
    /* slot 1 is silent: one INSTALL without code; slot 2: the words, then its INSTALL */
    assert(logged == before + 3);
    const Logged *s = &log_[before];
    assert(s[0].command == PEER_AUDIO_VOICE_INSTALL && s[0].bank == 1 && s[0].count == 0);
    assert((s[0].offset >> 8) == 5 && (s[0].offset & 1) == 1);
    assert(s[1].command == PEER_AUDIO_VOICE_WRITE && s[1].bank == 2 &&
           s[1].count == sizeof(b.bytes) / 2);
    assert(memcmp(s[1].data, b.bytes, sizeof(b.bytes)) == 0);
    assert(s[2].command == PEER_AUDIO_VOICE_INSTALL && s[2].bank == 2 &&
           s[2].count == sizeof(b.bytes) / 2);
    assert((s[2].offset >> 8) == 9 && s[2].generation == s[1].generation);
    for (unsigned i = 0; i < DK_VH_RANGES; ++i) { /* the ranges are the machine's, big endian */
        assert(s[2].data[2 * i + 1] == i && s[2].data[2 * (DK_VH_RANGES + i) + 1] == 100 + i);
    }
    /* what MAIN holds did not change, and a step after the end gives nothing more */
    assert(voice_host_state.type_state[0] == VH_SILENT &&
           voice_host_state.type_state[1] == VH_VOICE);
    assert(voice_host_reconcile_step(&voice_host_state) == DK_OK && logged == before + 3);
    /* the next restart installs them again, once */
    voice_host_reconcile_begin(&voice_host_state);
    assert(reconcile_until_done() == DK_OK && logged == before + 6);
}

static void test_a_call_in_flight_starts_again_after_the_held_types(void)
{
    Voice a, b;
    two_types(&a, &b);
    Voice c;
    make_voice(&c, 0x33);
    uint32_t type = 7;
    assert(voice_host_install(&voice_host_state, &c.req, &type) ==
           DK_VH_LOADING); /* the first write is in flight */
    assert(voice_host_state.call.have_ticket && voice_host_state.call.phase == PH_WRITE);
    unsigned before = logged;
    voice_host_reconcile_begin(&voice_host_state);
    assert(!voice_host_state.call.have_ticket && voice_host_state.call.sent == 0 && abandons >= 1);
    assert(reconcile_until_done() == DK_OK);
    assert(logged == before + 3); /* the held types only: the call's type is not held yet */
    /* the caller's repeats go on from the first write of its own voice */
    assert(install_until_done(&silent_req, 7) == DK_OK);
    const Logged *w = &log_[before + 3];
    assert(w[0].command == PEER_AUDIO_VOICE_WRITE && w[0].bank == 3 && w[0].offset == 0);
    assert(memcmp(w[0].data, c.bytes, sizeof(c.bytes)) == 0);
    assert(w[1].command == PEER_AUDIO_VOICE_INSTALL && voice_host_state.kit[2] == 7);
}

static void test_a_call_that_replaces_a_held_type_retires_it_again_first(void)
{
    Voice a, b;
    two_types(&a, &b);
    uint32_t type = 5;
    Voice c;
    make_voice(&c, 0x44);
    /* the parked type 5 takes the voice over: its retire went out, the write is in flight */
    assert(voice_host_install(&voice_host_state, &c.req, &type) == DK_VH_LOADING);
    for (unsigned i = 0; i < 4 && voice_host_state.call.phase != PH_WRITE; ++i) {
        type = 5;
        (void)voice_host_install(&voice_host_state, &silent_req, &type);
    }
    assert(voice_host_state.call.phase == PH_WRITE);
    voice_host_reconcile_begin(&voice_host_state);
    assert(voice_host_state.call.phase ==
           PH_RETIRE_OLD); /* the type is held (silent) and installed again below */
    assert(reconcile_until_done() == DK_OK);
    unsigned before = logged;
    assert(install_until_done(&silent_req, 5) == DK_OK);
    assert(log_[before].command == PEER_AUDIO_VOICE_RETIRE && log_[before].bank == 1);
    assert(voice_host_state.type_state[0] == VH_VOICE);
}

static void test_a_refusal_of_the_peer_ends_the_reconcile(void)
{
    Voice a, b;
    two_types(&a, &b);
    voice_host_reconcile_begin(&voice_host_state);
    reply = DK_E_FORMAT;
    assert(reconcile_until_done() == DK_E_FORMAT);
    assert(voice_host_state.recon.op == VH_OP_NONE && !voice_host_state.recon.have_ticket);
    reply = DK_OK; /* the next epoch starts it again from the first type */
    unsigned before = logged;
    voice_host_reconcile_begin(&voice_host_state);
    assert(reconcile_until_done() == DK_OK && logged == before + 3);
}

/* The calls ask PeerLink: while the peer is not ready they answer LOADING (an install is not accepted: no type is held) and send nothing; once the wait ran out they fail, and a call in
 * progress is given up with them. */
static void test_the_calls_wait_for_the_peer_and_fail_when_it_does_not_come(void)
{
    Voice a, b;
    two_types(&a, &b);
    unsigned before = logged;
    dk_voice_stats stats;
    link_status = DK_E_BUSY;
    uint32_t type = 11;
    Voice c;
    make_voice(&c, 0x55);
    assert(voice_host_install(&voice_host_state, &c.req, &type) == DK_VH_LOADING && type == 0);
    assert(voice_host_retire(&voice_host_state, 9) == DK_VH_LOADING);
    assert(voice_host_stats(&voice_host_state, 9, &stats) == DK_VH_LOADING);
    assert(voice_host_count(&voice_host_state, 1, 0) == DK_VH_LOADING);
    assert(logged == before && voice_host_state.call.op == VH_OP_NONE);
    link_status = DK_E_PEER_NOT_READY;
    type = 11;
    assert(voice_host_install(&voice_host_state, &c.req, &type) == DK_E_PEER_NOT_READY);
    assert(voice_host_retire(&voice_host_state, 9) == DK_E_PEER_NOT_READY);
    assert(logged == before);
    /* an install in flight when the wait runs out is given up, and its type is free again */
    link_status = DK_OK;
    type = 11;
    assert(voice_host_install(&voice_host_state, &c.req, &type) == DK_VH_LOADING);
    assert(voice_host_state.call.op == VH_OP_INSTALL);
    link_status = DK_E_PEER_NOT_READY;
    type = 11;
    assert(voice_host_install(&voice_host_state, &silent_req, &type) == DK_E_PEER_NOT_READY);
    assert(voice_host_state.call.op == VH_OP_NONE && voice_host_state.type_state[2] == VH_FREE);
}

int main(void)
{
    test_every_held_type_is_installed_again_once_from_what_the_host_kept();
    test_a_call_in_flight_starts_again_after_the_held_types();
    test_a_call_that_replaces_a_held_type_retires_it_again_first();
    test_a_refusal_of_the_peer_ends_the_reconcile();
    test_the_calls_wait_for_the_peer_and_fail_when_it_does_not_come();
    return 0;
}
