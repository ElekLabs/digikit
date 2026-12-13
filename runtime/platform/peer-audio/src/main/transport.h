#ifndef DK_PEER_AUDIO_TRANSPORT_H
#define DK_PEER_AUDIO_TRANSPORT_H

#include "../wire.h"
#include <stdbool.h>

enum {
    PEER_AUDIO_INFO_MAGIC = 0x444b5054, /* DKPT */
    PEER_AUDIO_INFO_VERSION = 4,
    PEER_AUDIO_PENDING = 1,
    /* poll: the peer restarted while the command was outstanding (the version word stopped being the wire version). The command is gone; the owner submits it again once the
     * peer is back (submit answers DK_E_BUSY until then). */
    PEER_AUDIO_RESTARTED = 2,
};

typedef struct PeerAudioRequest {
    uint32_t command, bank, generation, offset, count;
} PeerAudioRequest;

/* Call from the MAIN UI task. A successful submit copies the data and gives the caller a
 * ticket. The owner consumes the reply with poll or releases its claim with abandon. An abandoned
 * command still runs, and the mailbox waits for the peer to acknowledge it before reuse. An owner that
 * does not poll does not block the mailbox: once the peer answered, the next submit keeps the answer
 * for the owner's later poll (a few answers are kept; the oldest is dropped when they overflow).
 * All counts and offsets of writes are in 16-bit words. Data buffers hold big-endian words. */
typedef struct PeerAudioInfo {
    uint32_t magic, version, chunk_words, renderer_bytes, tracks;
    int32_t (*submit)(const PeerAudioRequest *request, const uint8_t *data, uint32_t bytes,
                      uint32_t *ticket);
    int32_t (*poll)(uint32_t ticket);
    void (*abandon)(uint32_t ticket);
} PeerAudioInfo;

extern const PeerAudioInfo peer_audio_info;

/* From the block interrupt, for the pump (pump.c): post a POOL_WRITE of `request->count` words (`words` is word aligned, padded to whole 32-bit words) when the mailbox is idle
 * and the task is not inside a call that uses it. False: not now, nothing written. Not for the task: it submits. */
bool peer_audio_send_chunk(const PeerAudioRequest *request, const int16_t *words);

/* Task: let the pump past what an owner who is not coming back leaves in the mailbox. The sample store calls it on every write, which only fills the ring and so never submits: the
 * answered command nobody polled is settled for its ticket (as the next submit does), a reply nobody copied is released (a copy is made in the call of the poll), and a command that a
 * peer restart lost is dropped, with the chunks queued for the peer that was there. Returns `DK_E_DSP_XFER` once when the peer has been away for the bound of the wait (about a minute; the wait of
 * `submit` is the same), else 0. */
int32_t peer_audio_settle_idle(void);

/* The token that the peer answered to the POOL_RESERVE whose ticket the last `poll` completed (it comes back in `generation`, wire.h; a poll of a command that submit settled
 * gives the token it saved). For the sample store of this module (sample_store.c); not part of PeerAudioInfo. */
uint32_t peer_audio_reply_token(void);

/* Copy the first `words` 32-bit words of the reply to the command whose ticket the last `poll` completed (the pcm[] of the mailbox, as the peer wrote them). False when that reply is
 * gone: the answer was settled for an owner that was away and the mailbox has been reused since; the owner asks again. Read it right after the poll, in the same call. */
bool peer_audio_reply_words(uint32_t *out, uint32_t words);

#endif
