/* mapping_fill: what the screen shows, from the page; the rows that the screen holds go back to the cursors. The view and the stories use it. */
#ifndef MIDI_MAPPING_FILL_H
#define MIDI_MAPPING_FILL_H
#include "mapping_page.h"

/* Draws the page in `c`; `scroll` is the caller's, kept between draws. */
void mapping_fill_draw(const dk_canvas *c, mapping_page *page, dk_scroll_text *scroll);

#endif
