#include "playhead.h"
#include "peer_link.h"
#include "../wire.h"

extern volatile PeerAudioWire *const peer_audio_mailbox;

enum { BEAT_BOUND_BLOCKS = 2 };

static uint32_t
    wanted; /* the selection the runtime asked for: the track + 1 and the generation (wire.h) */

/* Put the selection into the mailbox when it holds another one, and clear the answer with it. The cleared answer names the other generation than the new selection, so it is never taken for
 * a word made for it. Returns whether it wrote. */
static bool apply(volatile PeerAudioWire *wire)
{
    if (wire->playhead_select == wanted)
        return false;
    wire->playhead_select = wanted;
    wire->playhead = (wanted & PEER_PLAYHEAD_GENERATION_MASK) ^ 0x20000000u;
    return true;
}

int32_t peer_audio_playhead_select(uint32_t wire)
{
    wanted = wire;
    if (peer_link_beating(BEAT_BOUND_BLOCKS))
        apply(peer_audio_mailbox);
    return 0;
}

int32_t peer_audio_playhead(uint32_t *word)
{
    uint32_t answer = 0;
    int32_t answered = 0;
    if (peer_link_beating(BEAT_BOUND_BLOCKS) && !apply(peer_audio_mailbox)) {
        answer = peer_audio_mailbox->playhead;
        answered = 1;
    }
    if (word)
        *word = answer;
    return answered;
}
