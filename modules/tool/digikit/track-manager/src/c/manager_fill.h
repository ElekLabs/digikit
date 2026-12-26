/* manager_fill: the track manager's view struct from the track names. The view (manager_view.c) and the stories call it, so both show the same texts and marks. */
#ifndef MANAGER_FILL_H
#define MANAGER_FILL_H
#include <stdint.h>

#include "manager_screen.h"
#include "track_names.h"
#include "track_text.h"

/* Sets every field of `screen`. `line` holds the text under the title, so it lives as long as `screen`. */
static inline void manager_fill(manager_screen *screen, char line[TRACK_TEXT_LINE_MAX],
                                const track_names *names, uint32_t cursor)
{
    uint32_t named = 0;
    for (uint32_t t = 0; t < names->count && t < 32; t++)
        if (track_names_name_of(names, t)[0])
            named |= 1u << t;
    track_text_line(line, cursor, track_names_name_of(names, cursor));
    screen->count = names->count;
    screen->cursor = cursor;
    screen->named = named;
    screen->line = line;
}

#endif
