#ifndef DK_PEER_AUDIO_PEER_LINK_H
#define DK_PEER_AUDIO_PEER_LINK_H

/* PeerLink: the one owner of "is the peer up" on MAIN. It is the only reader of the mailbox's `version`, `epoch` and `heartbeat` words (wire.h); the transport, the sample store and the
 * voice host ask it and never look at the window themselves (the pump's interrupt reads only `peer_link_running`).
 *
 *   OFFLINE     no valid version word seen: the word is 0, the stock fill, a RAM pattern, or a peer that has not started (a word means something only with the 'DPA' magic and the
 *               wire version).
 *   BOOTING     a valid word and epoch were seen; the receiver has not shown its frame counter move yet (the word may be left over from a boot before).
 *   RUNNING     the frame counter moves. The epoch is the boot the clients' state is in sync with.
 *   LOST        the counter stalled for PEER_LINK_STALL_BLOCKS, the word went invalid, or the epoch changed under a running link. Nothing is sent.
 *   RECOVERING  the peer is alive again under a new epoch (it restarted, for any reason: a boot of the device or a restart the stock firmware made): the owners re-apply their state
 *               (peer_reconcile.h) while the transport admits only that traffic.
 * A request is stamped with the epoch it was sent under (transport.c); an answer of another epoch is dropped. A peer wire version other than ours is incompatible (DK_E_CONTRACT).
 *
 * The state is private to peer_link.c and changes in one function, which also reports the change as a PEER_EVENT of the runtime log (events.h). The time is the runtime's block clock. */

#include "events.h"
#include <stdbool.h>
#include <stdint.h>

typedef enum PeerLinkState {
    PEER_LINK_OFFLINE = 0,
    PEER_LINK_BOOTING,
    PEER_LINK_RUNNING,
    PEER_LINK_LOST,
    PEER_LINK_RECOVERING,
} PeerLinkState;

typedef enum PeerLinkCause {
    PEER_LINK_SEEN = 1,   /* a valid version word and epoch appeared */
    PEER_LINK_ALIVE,      /* the frame counter moved */
    PEER_LINK_STALLED,    /* the frame counter did not move for PEER_LINK_STALL_BLOCKS */
    PEER_LINK_GONE,       /* the version word is not a valid one any more */
    PEER_LINK_NEW_EPOCH,  /* the epoch changed */
    PEER_LINK_RESUMED,    /* the same epoch moves again after a stall: the peer kept its state */
    PEER_LINK_RECONCILED, /* the owners re-applied their state */
    PEER_LINK_RECONCILE_FAILED, /* a reconcile step was refused: the next epoch seen, or the next sign of life, starts it again */
    PEER_LINK_MARKED, /* peer_link_mark_lost */
} PeerLinkCause;

enum {
    PEER_LINK_STALL_BLOCKS = 1500, /* one second of the 1500 Hz block clock without a frame */
    PEER_LINK_WAIT_BLOCKS =
        60 *
        1500, /* how long a request waits for the peer before it is refused (a long stock upload fits) */
};

/* Read the window and the clock and move the state. Task context, once for each UI pass (the events drain calls it), and from `peer_link_acquire`. */
void peer_link_poll(void);

PeerLinkState peer_link_state(void);
/* The boot epoch the link is in (0 while OFFLINE). */
uint32_t peer_link_epoch(void);

/* The epoch the owners are in sync with, for the SampleStore table (`dk_sample_store_v1.epoch`): the link's epoch while RUNNING, 0 in every other state. */
uint32_t peer_link_ready_epoch(void);

/* The transport's question: may a command go to the mailbox now? 0 in RUNNING and RECOVERING; DK_E_CONTRACT for another wire version; DK_E_BUSY otherwise. No time bound. */
int32_t peer_link_admit(void);
/* A client's question (the voice host, the sample store): 0 only in RUNNING. DK_E_BUSY while the peer is not ready (the call answers LOADING and is repeated), DK_E_CONTRACT for another wire
 * version, DK_E_PEER_NOT_READY once the wait passed PEER_LINK_WAIT_BLOCKS: the peer is not ready, and the call fails with a message instead of loading for ever. */
int32_t peer_link_acquire(void);
/* Task context, polls first: RUNNING and the peer's frame counter moved within the last `bound` ticks of the block clock (peer_heartbeat.h). For a reader of a value the receiver rewrites in every frame
 * (the playhead): the link stays RUNNING up to PEER_LINK_STALL_BLOCKS after the receiver stopped, and a frozen value must not be taken as a live one in that time. */
bool peer_link_beating(uint32_t bound);

/* Interrupt-safe: RUNNING or RECOVERING, as of the last poll. For the pump only. */
bool peer_link_running(void);

/* Another owner learned that the peer is gone (not needed by the window reads): go LOST. */
void peer_link_mark_lost(void);

/* Events: `listening` is whether a log sink listens (events are kept only then); pop the next state change. One call gives at most one event. */
void peer_link_listen(bool listening);
bool peer_link_event_next(PeerLogEvent *out);

#endif
