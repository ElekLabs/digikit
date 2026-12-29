/* mapping_rows: the rows of the detail list over a mapping_list, all of it or one group: a row for each mapping and a heading row before each next group. It is a view of
 * the list, with no state of the list's own; it holds the texts of the row that it built last. */
#ifndef MIDI_MAPPING_ROWS_H
#define MIDI_MAPPING_ROWS_H
#include <dk/ui/components/detail_list.h>

#include "mapping_list.h"

/* `only` for all groups. */
#define MAPPING_ALL_GROUPS 0xffffffffu

typedef struct mapping_rows {
    const mapping_list *list;
    uint32_t only;
    /* the texts of the last built row */
    mapping_info info;
    char group[MAPPING_TEXT_BYTES]; /* the heading of the view */
    char heading[MAPPING_TEXT_BYTES], source[MAPPING_TEXT_BYTES], channel[MAPPING_TEXT_BYTES];
} mapping_rows;

/* The rows of `list`, or of its group `only`. */
void mapping_rows_of(mapping_rows *r, const mapping_list *list, uint32_t only);
/* The rows, headings included. */
uint32_t mapping_rows_count(const mapping_rows *r);
/* The mapping on `row`; NULL for a heading or past the end. */
const dk_midi_row *mapping_rows_at(const mapping_rows *r, uint32_t row);
/* The row of the mapping in `slot`, or -1. */
int32_t mapping_rows_of_slot(const mapping_rows *r, uint32_t slot);
/* The rows as the list of a focus takes them: a heading is no place for the cursor. `r` must stay while the view is used. */
dk_browser_view mapping_rows_browser(mapping_rows *r);
/* The detail list with the cursor on `cursor`. `group` is the heading of the cursor's row. `r` must stay while the view is used. */
dk_detail_list_view mapping_rows_view(mapping_rows *r, uint32_t cursor);

#endif
