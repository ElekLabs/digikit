/* shortcuts_fill: what the screen shows, from the page and its lists. The view and the stories use it. */
#ifndef SHORTCUTS_FILL_H
#define SHORTCUTS_FILL_H
#include "page_lists.h"
#include "shortcuts_screen.h"

/* The screen struct and what it points at; it must stay while the screen draws. */
typedef struct shortcuts_shown {
    shortcuts_screen screen;
    const shortcut_page *page;
    page_lists *lists;
    char title[SHORTCUT_LINE_BYTES], note[SHORTCUT_LINE_BYTES];
} shortcuts_shown;

/* Fills `out` for one draw of `p`; `scroll` is the caller's, kept between draws. */
void shortcuts_fill(shortcuts_shown *out, const shortcut_page *p, page_lists *lists,
                    dk_scroll_text *scroll);

#endif
