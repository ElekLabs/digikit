#ifndef DK_PEER_AUDIO_PEER_HEARTBEAT_H
#define DK_PEER_AUDIO_PEER_HEARTBEAT_H

/* PeerHeartbeat: the proof of life of the peer. The receiver advances a frame counter in every audio frame (`heartbeat` of the mailbox, wire.h); MAIN samples it on the runtime's
 * block clock. A counter that has not moved for a bounded time means the receiver is not running. Pure arithmetic on the two readings: PeerLink (peer_link.h) owns the reads. */

#include <stdbool.h>
#include <stdint.h>

typedef struct PeerHeartbeat {
    uint32_t counter;  /* the last counter value seen */
    uint32_t moved_at; /* the clock at which it last changed (or was first seen) */
} PeerHeartbeat;

/* Start watching: `counter` is the first reading, taken at `now`. */
void peer_heartbeat_arm(PeerHeartbeat *hb, uint32_t counter, uint32_t now);
/* A new reading. True when the counter moved since the last one. */
bool peer_heartbeat_beat(PeerHeartbeat *hb, uint32_t counter, uint32_t now);
/* True when the counter has not moved for more than `bound` clock ticks (wrapping arithmetic). */
bool peer_heartbeat_stalled(const PeerHeartbeat *hb, uint32_t now, uint32_t bound);

#endif
