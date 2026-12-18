#ifndef DK_PEER_AUDIO_MAIN_EVENTS_H
#define DK_PEER_AUDIO_MAIN_EVENTS_H

#include "../wire.h"

/* The arguments of one runtime log event, as `dk_log_event` takes them: `kind` is a DK_LOG_* kind of <dk/shared/log_kinds.h>. */
typedef struct PeerLogEvent {
    uint32_t kind;
    uint32_t arg[5];
} PeerLogEvent;

/* Codes of PEER_EVENT that MAIN's drain makes (the receiver's are PeerEventCode of wire.h). */
enum {
    PEER_EVENT_BAD_WINDOW =
        0x80, /* a = the magic word, b = version and cpu word: the record area is not ours or not a version this drain reads */
    PEER_EVENT_LOST = 0x81, /* a = records that the ring overwrote before they were read */
    PEER_EVENT_LINK =
        0x82, /* PeerLink changed state (peer_link.h): generation = the link's epoch, a = the new state, b = the old state, c = the cause (PeerLinkCause) */
    PEER_EVENT_NOT_READY =
        0x83, /* a request waited for the peer past PEER_LINK_WAIT_BLOCKS and was refused: a = the state of the link */
};

/* The drain of the peer events (docs/INSTRUMENTATION.md "Peer events"). `listening` is non-zero while a log sink takes events. One call gives at most one event:
 * returns 1 and fills `out`, or 0 when there is nothing new. The runtime calls it once for each UI pass until it returns 0 (a small bound).
 *   - Not listening: the window is not read. When it was listening before, `enable` is cleared once; otherwise this is one test and a return.
 *   - Listening: `enable` is set (once), then new boot steps (PEER_STAGE: generation, step, detail) and ring records (PEER_EVENT: generation, code, a, b, c) are given in order.
 *     The drain remembers the generation, the last step and the head it has given, so a call repeats nothing, a new generation restarts both, and a boot step is given
 *     once whatever the sink missed before it listened. A window whose magic is set but is not this format is reported once as PEER_EVENT_BAD_WINDOW, and read no more
 *     until it changes. */
uint32_t peer_audio_events_next(uint32_t listening, PeerLogEvent *out);

#endif
