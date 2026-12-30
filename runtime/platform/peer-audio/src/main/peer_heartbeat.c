#include "peer_heartbeat.h"

void peer_heartbeat_arm(PeerHeartbeat *hb, uint32_t counter, uint32_t now)
{
    hb->counter = counter;
    hb->moved_at = now;
}

bool peer_heartbeat_beat(PeerHeartbeat *hb, uint32_t counter, uint32_t now)
{
    if (counter == hb->counter)
        return false;
    hb->counter = counter;
    hb->moved_at = now;
    return true;
}

bool peer_heartbeat_stalled(const PeerHeartbeat *hb, uint32_t now, uint32_t bound)
{
    return now - hb->moved_at > bound;
}
