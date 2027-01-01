/* morph_page: the page of MORPH without drawing: what it shows and what a key does. A turn of any knob moves the position, YES puts MORPH off, NO and LEFT go back. */
#ifndef DK_SNAPSHOTS_MORPH_PAGE_H
#define DK_SNAPSHOTS_MORPH_PAGE_H
#include <dk/platform/input_event.h>

#include "../edit/yes_key.h"
#include "morph.h"

typedef struct morph_page {
    uint8_t open;
    uint8_t a, b;             /* the ends, 0 for one that is not set */
    uint8_t knobs_a, knobs_b; /* what each holds */
    uint8_t on;               /* MORPH is on in the live kit */
    int32_t refused;          /* 0, or why the page cannot be read or the off was refused */
    yes_key yes;
    const morph *knob;
} morph_page;

typedef enum morph_page_answer {
    MORPH_PAGE_PASS,
    MORPH_PAGE_TAKEN,
    MORPH_PAGE_BACK, /* to the page of the 16 */
} morph_page_answer;

/* What the page shows under the bar and at the bottom, and where the bar stands. */
typedef struct morph_page_words {
    int32_t position; /* 0 to 127, -1 while MORPH is off */
    const char *value, *hint;
    char number[12];
} morph_page_words;

void morph_page_open(morph_page *page, const snapshots_calls *calls, const morph *knob);
/* Reads again what is set and what is on. */
void morph_page_load(morph_page *page, const snapshots_calls *calls);
/* One event; a turn changes `knob->value`, which the pass acts on. */
morph_page_answer morph_page_key(morph_page *page, const snapshots_calls *calls, morph *knob,
                                 const dk_input_event *e);
void morph_page_say(const morph_page *page, morph_page_words *out);

#endif
