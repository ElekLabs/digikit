/* The transport under the real MAIN side of the peer audio module (runtime/platform/peer-audio/src/main) for the host test in
 * ../real_host.rs: the peer is a fake that acknowledges every command at once. Everything above the transport (the voice host,
 * the owner map, the sample store) is the real source, built into the same library. */
#include "../../../../../../runtime/platform/peer-audio/src/main/dsp_host.h"
#include "../../../../../../runtime/platform/peer-audio/src/main/voice_host.h"
#include "../../../../../../runtime/platform/peer-audio/src/main/owner_map.h"
#include "../../../../../../runtime/platform/peer-audio/src/main/sample_store.h"
#include <dk/core/status.h>
#include <string.h>

static uint32_t next_ticket = 100;

static int32_t fake_submit(const PeerAudioRequest *r, const uint8_t *data, uint32_t bytes,
                           uint32_t *ticket)
{
    (void)r;
    (void)data;
    (void)bytes;
    *ticket = next_ticket++;
    return DK_OK;
}

static int32_t fake_poll(uint32_t ticket)
{
    (void)ticket;
    return DK_OK;
}

static void fake_abandon(uint32_t ticket)
{
    (void)ticket;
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

/* The pump's ring is the real one (pump.c); nothing posts from it here. */
bool peer_audio_send_chunk(const PeerAudioRequest *request, const int16_t *words)
{
    (void)request;
    (void)words;
    return false;
}

uint32_t peer_audio_reply_token(void)
{
    return 77;
}

bool peer_audio_reply_words(uint32_t *out, uint32_t words)
{
    memset(out, 0, words * 4);
    return true;
}

const void *shim_dsp_host_table(void)
{
    memset(&voice_host_state, 0, sizeof(voice_host_state));
    memset(&owner_map, 0, sizeof(owner_map));
    memset(&sample_store_state, 0, sizeof(sample_store_state));
    return &dsp_host_info;
}

/* MAIN's link to the peer (peer_link.c) is real over a fake peer that is always up: its mailbox window holds the version and an epoch, and each read of
 * the runtime's block clock moves the clock and the peer's heartbeat. The reconcile of the owners is a stub that is done at once (it has tests of its own). */
static PeerAudioWire fake_wire = {.version = PEER_AUDIO_V10, .epoch = 1};
volatile PeerAudioWire *const peer_audio_mailbox = &fake_wire;

uint32_t dkrt_blocks(void)
{
    static uint32_t blocks;
    ++fake_wire.heartbeat;
    return blocks += 10;
}

void peer_reconcile_begin(void)
{
}

int32_t peer_reconcile_step(void)
{
    return 0;
}
