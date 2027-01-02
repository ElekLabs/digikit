/* header_state: see header_state.h. */
#include "header_state.h"

#define NOTE_PASSES (1000 / HEADER_TICK_MS)

void header_state_note(header_state *s, const header_line *line)
{
    s->note = *line;
    s->note_left = NOTE_PASSES + 1; /* the first pass of the timer shows it */
}

void header_state_follow(header_state *s, header_source source)
{
    s->source = source;
    s->source_line.icon = 0;
    s->source_line.words[0] = 0;
    s->source_line.right[0] = 0;
}

header_do header_state_pass(header_state *s)
{
    if (s->note_left)
        s->note_left--;
    if (s->source && !s->source(&s->source_line))
        s->source = 0;
    if (s->note_left || s->source)
        return s->view == HEADER_CLOSED ? HEADER_OPENS : HEADER_KEEP;
    if (s->view == HEADER_OPEN) {
        s->view = HEADER_CLOSING;
        return HEADER_SHUTS;
    }
    return s->view == HEADER_CLOSED ? HEADER_STOP : HEADER_KEEP;
}

void header_state_opened(header_state *s)
{
    s->view = HEADER_OPEN;
}

void header_state_closed(header_state *s)
{
    s->view = HEADER_CLOSED;
}

const header_line *header_state_line(const header_state *s)
{
    if (s->note_left)
        return &s->note;
    return s->source ? &s->source_line : 0;
}

void header_state_clear(header_state *s)
{
    s->note_left = 0;
    s->source = 0;
}
