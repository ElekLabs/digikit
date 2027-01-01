#include "ask.h"

#include <dk/platform/gen/reply_words.h>

void dl_ask_observe(DlAsk *ask, unsigned int status)
{
    unsigned int faults = status >> (8u + DK_REPLY_FAULT_SHIFT);
    if (faults != ask->faults)
        ask->frames = DL_ASK_FRAMES;
    ask->faults = faults;
}

int dl_ask_wanted(const DlAsk *ask, int probe)
{
    return probe || ask->frames != 0u;
}

void dl_ask_sent(DlAsk *ask)
{
    if (ask->frames != 0u)
        ask->frames--;
}
