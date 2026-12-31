/* grouped_rows: the rows of a list with a heading before each next group, and none before the first: the list of mappings and the list of actions have this shape. It
 * keeps nothing: the caller says which of its items show, and the group of each. */
#ifndef MIDI_GROUPED_ROWS_H
#define MIDI_GROUPED_ROWS_H
#include <stdint.h>

/* 1 when item `index` shows, with its group in `*group`. */
typedef int grouped_item_fn(const void *arg, uint32_t index, uint32_t *group);

/* What one row is. */
typedef struct grouped_row {
    int32_t item;      /* the index of its item, or -1 for a heading */
    uint32_t group;    /* of the item, or that the heading is for */
    uint32_t position; /* of the item, or of the one below the heading, among the items that show */
} grouped_row;

/* Walks `items` items to `row`; `*rows` receives the number of rows, headings included. 1 when there is such a row, and `out` is it. */
int grouped_rows_at(uint32_t items, grouped_item_fn *item, const void *arg, uint32_t row,
                    grouped_row *out, uint32_t *rows);

#endif
