/* mapping_screen: the page drawn with the components of the catalogue: the detail list or the empty page, the filter beside the names of a group, and the menu over the
 * list. It only draws: the caller says what shows (mapping_fill.h). */
#ifndef MIDI_MAPPING_SCREEN_H
#define MIDI_MAPPING_SCREEN_H
#include <dk/ui/ui.h>

typedef struct mapping_screen {
    const dk_detail_list_view *list; /* NULL: the empty page */
    const dk_glyph *empty_picture;   /* of the empty page */
    const char *empty_words;         /* the words of the empty page */
    const char *empty_hint;          /* the word of its hint, or NULL */
    const dk_side_panel_view
        *filter; /* NULL, or the filter; `list` is then drawn as names beside it */
    const dk_side_panel_view *menu; /* NULL, or the menu over the list */
    dk_scroll_text *scroll;         /* of a long name, kept between draws */
} mapping_screen;

/* Draws `s` in `c`, the whole screen, and learns how many rows the list and the panel show. */
typedef struct mapping_screen_shown {
    uint32_t list_rows, panel_rows;
} mapping_screen_shown;

mapping_screen_shown mapping_screen_draw(const dk_canvas *c, const mapping_screen *s);

#endif
