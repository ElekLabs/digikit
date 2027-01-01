/* clip_keys: see clip_keys.h. */
#include "clip_keys.h"

#include <dk/shared/keys.h>

int clip_keys_take(clip_keys *keys, const dk_input_event *e, clip_key *asked)
{
    *asked = CLIP_NONE;
    if (e->kind != DK_INPUT_KEY)
        return 0;
    const clip_key which = e->control == DK_KEY_RECORD ? CLIP_COPY
                           : e->control == DK_KEY_STOP ? CLIP_PASTE
                           : e->control == DK_KEY_PLAY ? CLIP_CLEAR
                                                       : CLIP_NONE;
    if (which == CLIP_NONE)
        return 0;
    const uint8_t bit = (uint8_t)(1u << which);
    const int held = (keys->held & bit) != 0;
    if (!(e->flags & DK_INPUT_FLAG_DOWN)) {
        keys->held &= (uint8_t)~bit;
        return held;
    }
    /* a repeat of a held key asks for nothing more */
    if (held)
        return 1;
    if (!(e->flags & DK_INPUT_FLAG_FUNC))
        return 0;
    keys->held |= bit;
    *asked = which;
    return 1;
}
