#include "events.h"
#include "peer_link.h"
#include "transport.h"
#include <dk/shared/log_kinds.h>

extern volatile PeerAudioEvents *const peer_audio_events;

static struct {
    uint32_t on;                     /* `enable` is set in the window */
    uint32_t generation;             /* of the boot the counters below belong to */
    uint32_t step;                   /* the last boot step given */
    uint32_t head;                   /* the records given or counted lost, up to this head */
    uint32_t lost;                   /* records overwritten since the last PEER_EVENT_LOST */
    uint32_t bad_magic, bad_version; /* the window reported as not ours */
    uint32_t bad;                    /* non-zero once it was reported */
} drain;

static uint32_t stage(PeerLogEvent *out, uint32_t generation, uint32_t step, uint32_t detail)
{
    out->kind = DK_LOG_PEER_STAGE;
    out->arg[0] = generation;
    out->arg[1] = step;
    out->arg[2] = detail;
    out->arg[3] = out->arg[4] = 0;
    return 1;
}

static uint32_t event(PeerLogEvent *out, uint32_t generation, uint32_t code, uint32_t a, uint32_t b,
                      uint32_t c)
{
    out->kind = DK_LOG_PEER_EVENT;
    out->arg[0] = generation;
    out->arg[1] = code;
    out->arg[2] = a;
    out->arg[3] = b;
    out->arg[4] = c;
    return 1;
}

static uint32_t drain_window(uint32_t listening, PeerLogEvent *out)
{
    volatile PeerAudioEvents *w = peer_audio_events;
    if (!listening) {
        if (drain.on) {
            w->enable = 0;
            drain.on = 0;
        }
        return 0;
    }
    if (!drain.on) {
        w->enable = 1;
        drain.on = 1;
    }
    uint32_t magic = w->magic;
    uint32_t version_cpu = w->version_cpu;
    if (magic != PEER_EVENTS_MAGIC ||
        version_cpu != ((PEER_EVENTS_VERSION << 16) | PEER_CPU_PEER)) {
        if (magic == 0 ||
            (drain.bad && drain.bad_magic == magic && drain.bad_version == version_cpu))
            return 0;
        drain.bad = 1;
        drain.bad_magic = magic;
        drain.bad_version = version_cpu;
        return event(out, 0, PEER_EVENT_BAD_WINDOW, magic, version_cpu, 0);
    }
    drain.bad = 0;

    uint32_t generation = w->generation;
    if (generation != drain.generation) {
        drain.generation = generation;
        drain.step = 0;
        drain.head = 0;
        drain.lost = 0;
        /* entry.s clears `enable` when it finds no record area (the first boot): a listener that set it before that boot sets it again for every new generation. */
        w->enable = 1;
    }
    uint32_t step = w->step;
    if (step > PEER_BOOT_STEPS)
        step = PEER_BOOT_STEPS;
    if (drain.step < step) {
        ++drain.step;
        return stage(out, generation, drain.step, w->detail[drain.step - 1]);
    }

    uint32_t head = w->head;
    if (head - drain.head > PEER_EVENT_SLOTS) {
        /* the peer wrote more than the ring holds since the last drain: the oldest records are gone */
        uint32_t kept = head - PEER_EVENT_SLOTS;
        drain.lost += kept - drain.head;
        drain.head = kept;
    }
    if (drain.lost) {
        uint32_t lost = drain.lost;
        drain.lost = 0;
        return event(out, generation, PEER_EVENT_LOST, lost, 0, 0);
    }
    if (drain.head == head)
        return 0;
    PeerEventRecord record;
    volatile const PeerEventRecord *slot = &w->ring[drain.head & (PEER_EVENT_SLOTS - 1)];
    record.code = slot->code;
    record.arg[0] = slot->arg[0];
    record.arg[1] = slot->arg[1];
    record.arg[2] = slot->arg[2];
    uint32_t index = drain.head++;
    if (w->head - index > PEER_EVENT_SLOTS) {
        /* the peer wrapped onto this slot while it was copied: the copy is no record */
        ++drain.lost;
        return 0;
    }
    return event(out, generation, record.code, record.arg[0], record.arg[1], record.arg[2]);
}

/* The runtime calls this once for each UI pass, whether or not a sink listens, so it is also the tick of the link: PeerLink reads the window and moves its state, and the transport
 * settles what no owner polls. The window's own records come first, then the state changes of the link. */
uint32_t peer_audio_events_next(uint32_t listening, PeerLogEvent *out)
{
    peer_link_listen(listening != 0);
    peer_link_poll();
    peer_audio_service();
    uint32_t more = drain_window(listening, out);
    if (more)
        return more;
    return listening && peer_link_event_next(out) ? 1 : 0;
}
