/* learn_steps: see learn_steps.h. */
#include "learn_steps.h"

#include <dk/core/text.h>
#include <dk/design/screen_icons.h>

#include "mapping_refusal.h"
#include "mapping_text.h"

/* 2 s for the result of a press or a control; 3 s without a change is "a moment without input" */
#define RESULT_BLOCKS (2u * 1500u)
#define IDLE_BLOCKS (3u * 1500u)
/* 1 s of the header of the firmware after a change of the track or of the page */
#define PAGE_BLOCKS 1500u
/* 1 s of the name of the action before LEARN asks for its control */
#define NAME_BLOCKS 1500u

void learn_steps_reset(learn_steps *s)
{
    s->serial = 0;
    s->seen = 0;
    s->since = 0;
    s->track = 0;
    s->mark = 0;
    s->moved = 0;
    s->page = 0;
}

static void say(learn_screen *out, const dk_glyph *icon, uint32_t step, const char *words)
{
    out->icon = icon;
    out->step = step;
    dk_text_copy(out->words, sizeof out->words, words);
}

static void saved(learn_screen *out, const dk_midi_mapping *m)
{
    char source[MAPPING_TEXT_BYTES];
    mapping_text_source(source, m);
    say(out, &dk_screen_icon_tick, 3, source);
    dk_text_cat(out->words, sizeof out->words, out->words, " SAVED");
}

learn_shows learn_steps_show(learn_steps *s, const dk_midi_learn *state, uint32_t now,
                             int32_t track, int no_lights, const char *action, learn_screen *out)
{
    if (state->stage == DK_MIDI_LEARN_OFF)
        return LEARN_SHOWS_NOTHING;
    /* a menu over the page has no mark: the page that was under it is not a change */
    const int turned = state->page != 0 && s->mark != 0 && state->page != s->mark;
    if (s->seen && (track != s->track || turned)) {
        s->moved = now;
        s->page = 1;
    }
    s->track = track;
    if (state->page != 0)
        s->mark = state->page;
    if (s->page && now - s->moved >= PAGE_BLOCKS)
        s->page = 0;
    if (!s->seen || state->serial != s->serial) {
        /* a press or a control has a result to show at once */
        if (s->seen)
            s->page = 0;
        s->seen = 1;
        s->serial = state->serial;
        s->since = now;
    }
    const uint32_t age = now - s->since;
    if (state->stage == DK_MIDI_LEARN_CONTROL && action[0] && age < NAME_BLOCKS &&
        dk_midi_target_kind(&state->mapping) == DK_MIDI_ACTION)
        say(out, 0, 2, action);
    else if (state->stage == DK_MIDI_LEARN_CONTROL)
        /* a knob follows a control that moves; an action is mostly a key or a pad */
        say(out, &dk_screen_icon_move, 2,
            dk_midi_target_kind(&state->mapping) == DK_MIDI_ACTION ? "SEND A NOTE OR CC"
                                                                   : "MOVE A CONTROL");
    else if (state->reason && age < RESULT_BLOCKS)
        say(out, &dk_screen_icon_warn, 0, mapping_refusal_text(mapping_refusal_of(state->reason)));
    else if (state->slot != DK_MIDI_NO_SLOT && age < RESULT_BLOCKS)
        saved(out, &state->mapping);
    else if (!no_lights && age >= IDLE_BLOCKS)
        say(out, 0, 1, "NO: CANCEL");
    else
        say(out, &dk_screen_icon_press, 1, "PRESS A KNOB");
    return s->page ? LEARN_SHOWS_PAGE : LEARN_SHOWS_HEADER;
}
