#include "peer_link.h"
#include "peer_heartbeat.h"
#include "peer_reconcile.h"
#include <dk/core/status.h>
#include <dk/machines/gen/machine.h> /* DK_OK */
#include <dk/shared/log_kinds.h>

extern volatile PeerAudioWire *const peer_audio_mailbox;
extern uint32_t dkrt_blocks(
    void); /* the runtime's 1500 Hz block clock (0 when the image has none: then nothing ever stalls or times out) */

enum { EVENT_SLOTS = 8 };

static struct {
    PeerLinkState state;
    uint32_t epoch;        /* the epoch of BOOTING, RUNNING and RECOVERING */
    uint32_t synced_epoch; /* the epoch the owners' state is in sync with (0: none) */
    uint32_t seen_epoch;   /* LOST: the epoch whose counter is being watched (0: none yet) */
    PeerHeartbeat beat;
    bool incompatible; /* the word carries the magic of another wire version */
    bool waiting;      /* a client was refused for a peer that is not ready, since `wait_since` */
    bool refused;      /* the wait ran out and was reported */
    uint32_t wait_since;
    bool listening;
    PeerLogEvent events[EVENT_SLOTS];
    uint8_t head, tail; /* count up; the slot is the counter mod EVENT_SLOTS */
} link;

static void emit(uint32_t code, uint32_t a, uint32_t b, uint32_t c)
{
    if (!link.listening)
        return;
    if ((uint8_t)(link.head - link.tail) >= EVENT_SLOTS)
        ++link.tail; /* the oldest goes */
    PeerLogEvent *e = &link.events[link.head++ % EVENT_SLOTS];
    e->kind = DK_LOG_PEER_EVENT;
    e->arg[0] = link.epoch;
    e->arg[1] = code;
    e->arg[2] = a;
    e->arg[3] = b;
    e->arg[4] = c;
}

/* The one place the state changes. */
static void transition(PeerLinkState next, PeerLinkCause cause)
{
    PeerLinkState prev = link.state;
    link.state = next;
    emit(PEER_EVENT_LINK, next, prev, cause);
    if (next == PEER_LINK_RUNNING) {
        link.synced_epoch = link.epoch;
        link.waiting = link.refused = false;
    } else if (next == PEER_LINK_LOST) {
        link.seen_epoch = 0;
    } else if (next == PEER_LINK_RECOVERING) {
        peer_reconcile_begin();
    }
}

typedef struct Reading {
    bool up; /* the version word is ours and the epoch is set */
    uint32_t epoch, beat, now;
} Reading;

static Reading read_window(void)
{
    volatile PeerAudioWire *wire = peer_audio_mailbox;
    uint32_t version = wire->version;
    Reading r;
    r.epoch = wire->epoch;
    r.beat = wire->heartbeat;
    r.now = dkrt_blocks();
    r.up = version == PEER_AUDIO_V10 && r.epoch != 0;
    link.incompatible =
        version != PEER_AUDIO_V10 && (version & PEER_AUDIO_MAGIC_MASK) == PEER_AUDIO_MAGIC;
    return r;
}

static void poll_lost(const Reading *r)
{
    if (!r->up) {
        link.seen_epoch = 0;
        return;
    }
    if (r->epoch != link.seen_epoch) {
        link.seen_epoch = r->epoch;
        peer_heartbeat_arm(&link.beat, r->beat, r->now);
        return;
    }
    if (!peer_heartbeat_beat(&link.beat, r->beat, r->now))
        return;
    if (r->epoch == link.synced_epoch) {
        link.epoch = r->epoch;
        transition(PEER_LINK_RUNNING, PEER_LINK_RESUMED);
    } else {
        link.epoch = r->epoch;
        transition(PEER_LINK_RECOVERING, PEER_LINK_NEW_EPOCH);
    }
}

static void poll_recovering(const Reading *r)
{
    if (!r->up) {
        transition(PEER_LINK_LOST, PEER_LINK_GONE);
        return;
    }
    if (r->epoch != link.epoch) {
        transition(PEER_LINK_LOST, PEER_LINK_NEW_EPOCH);
        return;
    }
    peer_heartbeat_beat(&link.beat, r->beat, r->now);
    if (peer_heartbeat_stalled(&link.beat, r->now, PEER_LINK_STALL_BLOCKS)) {
        transition(PEER_LINK_LOST, PEER_LINK_STALLED);
        return;
    }
    int32_t step = peer_reconcile_step();
    if (step == DK_OK)
        transition(PEER_LINK_RUNNING, PEER_LINK_RECONCILED);
    else if (step < 0)
        transition(PEER_LINK_LOST, PEER_LINK_RECONCILE_FAILED);
}

static void poll_offline(const Reading *r)
{
    if (!r->up)
        return;
    link.epoch = r->epoch;
    peer_heartbeat_arm(&link.beat, r->beat, r->now);
    transition(PEER_LINK_BOOTING, PEER_LINK_SEEN);
}

static void poll_booting(const Reading *r)
{
    if (!r->up) {
        link.epoch = 0;
        transition(PEER_LINK_OFFLINE, PEER_LINK_GONE);
    } else if (r->epoch != link.epoch) {
        link.epoch = r->epoch; /* another boot while waiting for the first frame */
        peer_heartbeat_arm(&link.beat, r->beat, r->now);
    } else if (peer_heartbeat_beat(&link.beat, r->beat, r->now)) {
        transition(PEER_LINK_RUNNING, PEER_LINK_ALIVE);
    }
}

static void poll_running(const Reading *r)
{
    if (!r->up) {
        transition(PEER_LINK_LOST, PEER_LINK_GONE);
        return;
    }
    if (r->epoch != link.epoch) {
        transition(PEER_LINK_LOST, PEER_LINK_NEW_EPOCH);
        return;
    }
    peer_heartbeat_beat(&link.beat, r->beat, r->now);
    if (peer_heartbeat_stalled(&link.beat, r->now, PEER_LINK_STALL_BLOCKS))
        transition(PEER_LINK_LOST, PEER_LINK_STALLED);
}

/* No `switch` here or in `transition`: the compiler lays a jump table of a larger one in the text section, where the ISA check of the build reads it as code. */
void peer_link_poll(void)
{
    Reading r = read_window();
    if (link.state == PEER_LINK_OFFLINE)
        poll_offline(&r);
    else if (link.state == PEER_LINK_BOOTING)
        poll_booting(&r);
    else if (link.state == PEER_LINK_RUNNING)
        poll_running(&r);
    else if (link.state == PEER_LINK_LOST)
        poll_lost(&r);
    else
        poll_recovering(&r);
}

void peer_link_mark_lost(void)
{
    if (link.state == PEER_LINK_RUNNING || link.state == PEER_LINK_RECOVERING)
        transition(PEER_LINK_LOST, PEER_LINK_MARKED);
}

PeerLinkState peer_link_state(void)
{
    return link.state;
}

uint32_t peer_link_epoch(void)
{
    return link.state == PEER_LINK_OFFLINE ? 0 : link.epoch;
}

uint32_t peer_link_ready_epoch(void)
{
    return link.state == PEER_LINK_RUNNING ? link.epoch : 0;
}

bool peer_link_beating(uint32_t bound)
{
    peer_link_poll();
    return link.state == PEER_LINK_RUNNING &&
           !peer_heartbeat_stalled(&link.beat, dkrt_blocks(), bound);
}

bool peer_link_running(void)
{
    return link.state == PEER_LINK_RUNNING || link.state == PEER_LINK_RECOVERING;
}

int32_t peer_link_admit(void)
{
    if (peer_link_running())
        return 0;
    return link.incompatible ? DK_E_CONTRACT : DK_E_BUSY;
}

int32_t peer_link_acquire(void)
{
    peer_link_poll();
    if (link.state == PEER_LINK_RUNNING)
        return 0;
    if (link.incompatible)
        return DK_E_CONTRACT;
    uint32_t now = dkrt_blocks();
    if (!link.waiting) {
        link.waiting = true;
        link.wait_since = now;
        return DK_E_BUSY;
    }
    if (now - link.wait_since <= PEER_LINK_WAIT_BLOCKS)
        return DK_E_BUSY;
    if (!link.refused) {
        link.refused = true;
        emit(PEER_EVENT_NOT_READY, link.state, 0, 0);
    }
    return DK_E_PEER_NOT_READY;
}

void peer_link_listen(bool listening)
{
    link.listening = listening;
    if (!listening)
        link.head = link.tail = 0;
}

bool peer_link_event_next(PeerLogEvent *out)
{
    if (link.head == link.tail)
        return false;
    /* field by field: a struct assignment would call memcpy, which this object does not link */
    const PeerLogEvent *e = &link.events[link.tail++ % EVENT_SLOTS];
    out->kind = e->kind;
    for (uint32_t i = 0; i < 5; i++)
        out->arg[i] = e->arg[i];
    return true;
}
