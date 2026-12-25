/* page_title: the state of the device page's track and the title that says it. Pure. */
#ifndef PAGE_TITLE_H
#define PAGE_TITLE_H
#include "track_input.h"

#define PAGE_TITLE_MAX 40u

typedef enum page_state {
    PAGE_NO_TRACK, /* no project, or the selected track is not a voice track */
    PAGE_EDIT,     /* the track's generator is known: on or off, the cells can be turned */
    PAGE_TAKEN,    /* on, but another module owns the track: the cells can be turned */
    PAGE_GONE      /* the stored generator is not in this build */
} page_state;

page_state page_title_state(const track_input *in);

/* "T3 GRAVITY": the track and the generator's label (the ON cell shows on and off), with TAKEN after it when another module owns the track; a generator this build lacks is "T3 NO GENERATOR", and no
 * track is "NO TRACK". */
void page_title_make(char title[PAGE_TITLE_MAX], const track_input *in);

#endif
