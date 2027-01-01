/* header_state: what the one header line shows, and what its view does at each pass of its timer. It shows a note for a second, or the line of a source for as
   long as the source has one; a note covers the source's line while it lasts. All zero shows nothing. */
#ifndef DK_SNAPSHOTS_HEADER_STATE_H
#define DK_SNAPSHOTS_HEADER_STATE_H
#include "header_screen.h"

/* the period of the timer that shows lines */
#define HEADER_TICK_MS 50

/* One pass of the source: fills `out`; 0 when it has no line any more. */
typedef int (*header_source)(header_line *out);

typedef struct header_state {
    header_source source;
    header_line source_line, note;
    uint32_t note_left; /* passes */
    enum { HEADER_CLOSED, HEADER_OPEN, HEADER_CLOSING } view;
} header_state;

typedef enum header_do {
    HEADER_KEEP,  /* nothing to change */
    HEADER_OPENS, /* open the view; `header_opened` when it is open */
    HEADER_SHUTS, /* close the view */
    HEADER_STOP,  /* nothing to show and no view: the timer can stop */
} header_do;

void header_state_note(header_state *s, const header_line *line);
void header_state_follow(header_state *s, header_source source);
header_do header_state_pass(header_state *s);
void header_state_opened(header_state *s);
void header_state_closed(header_state *s);
/* The line to draw, or 0. */
const header_line *header_state_line(const header_state *s);
/* Forgets note and source; the view is as it was. */
void header_state_clear(header_state *s);

#endif
