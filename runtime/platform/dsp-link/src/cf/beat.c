#include "beat.h"

#include <dk/platform/gen/reply_words.h>

void dl_beat_observe(DlBeat *beat, unsigned int status)
{
    unsigned int bits = (status >> 8) & DK_REPLY_BEAT_MASK;
    unsigned int step;
    if (!beat->seen) {
        /* a record that stock left at zero says nothing */
        if (status == 0u)
            return;
        beat->seen = 1u;
        beat->blocks = bits;
        beat->last = bits;
        return;
    }
    /* the step since the last record, signed: the upper half of the range is a step back */
    step = (bits - beat->last) & DK_REPLY_BEAT_MASK;
    if (step > DK_REPLY_BEAT_MASK / 2u)
        step -= DK_REPLY_BEAT_MASK + 1u;
    beat->blocks += step;
    beat->last = bits;
}
