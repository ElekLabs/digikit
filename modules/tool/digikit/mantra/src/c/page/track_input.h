/* track_input: the selected track, as the device page reads it for one frame or input. */
#ifndef TRACK_INPUT_H
#define TRACK_INPUT_H
#include <stdint.h>

#include "generator.h"
#include "../settings/track_settings.h"

typedef struct track_input {
    const dk_generator_info *(*generator_at)(uint32_t index);
    uint32_t generator_count;
    int32_t track;                /* the selected track, below 0 for none */
    const track_setting *setting; /* 0 when `track` is below 0 */
    uint32_t taken;               /* 1 when another module has the track */
    uint32_t length;              /* the track's length in steps, 0 when unknown */
    int32_t steps_page;           /* the page on the trig keys, from 0; negative when unknown */
    int32_t position;             /* the current step; negative when stopped */
} track_input;

typedef enum page_state {
    PAGE_NO_TRACK, /* no project, or not a voice track */
    PAGE_EDIT,
    PAGE_TAKEN, /* on, but another module has the track */
    PAGE_GONE   /* the stored generator is not in this build */
} page_state;

static inline page_state track_input_state(const track_input *in)
{
    if (in->track < 0 || !in->setting)
        return PAGE_NO_TRACK;
    if (!in->setting->generator)
        return PAGE_GONE;
    return in->taken && in->setting->on ? PAGE_TAKEN : PAGE_EDIT;
}

#endif
