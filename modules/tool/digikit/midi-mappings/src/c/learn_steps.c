/* learn_steps: see learn_steps.h. */
#include "learn_steps.h"

#include <dk/core/text.h>

#include "mapping_refusal.h"

/* 2 s for the result of a press or a control; 3 s without a change is "a moment without input" */
#define RESULT_BLOCKS (2u * 1500u)
#define IDLE_BLOCKS (3u * 1500u)

void learn_steps_reset(learn_steps *s)
{
    s->serial = 0;
    s->seen = 0;
    s->since = 0;
}

static void say(learn_header *out, learn_icon icon, uint32_t step, const char *words)
{
    out->icon = icon;
    out->step = step;
    dk_text_copy(out->words, sizeof out->words, words);
}

static void saved(learn_header *out, const dk_midi_mapping *m)
{
    char source[MAPPING_TEXT_BYTES];
    mapping_text_source(source, m);
    say(out, LEARN_ICON_SAVED, 3, source);
    dk_text_cat(out->words, sizeof out->words, out->words, " SAVED");
}

int learn_steps_show(learn_steps *s, const dk_midi_learn *state, uint32_t now, int no_lights,
                     learn_header *out)
{
    if (state->stage == DK_MIDI_LEARN_OFF)
        return 0;
    if (!s->seen || state->serial != s->serial) {
        s->seen = 1;
        s->serial = state->serial;
        s->since = now;
    }
    const uint32_t age = now - s->since;
    if (state->stage == DK_MIDI_LEARN_CONTROL)
        say(out, LEARN_ICON_MOVE, 2, "MOVE A CONTROL");
    else if (state->reason && age < RESULT_BLOCKS)
        say(out, LEARN_ICON_WARN, 0, mapping_refusal_text(mapping_refusal_of(state->reason)));
    else if (state->slot != DK_MIDI_NO_SLOT && age < RESULT_BLOCKS)
        saved(out, &state->mapping);
    else if (!no_lights && age >= IDLE_BLOCKS)
        say(out, LEARN_ICON_NONE, 1, "NO: CANCEL");
    else
        say(out, LEARN_ICON_PRESS, 1, "PRESS A KNOB");
    return 1;
}
