/* knob_rows: the rows of the list of an opened snapshot: its knobs by track, narrowed to one track or all, with a heading before each next track and none before the
   first. */
#ifndef DK_SNAPSHOTS_KNOB_ROWS_H
#define DK_SNAPSHOTS_KNOB_ROWS_H
#include "../knob/knob_list.h"

#define KNOB_ROWS_TRACKS 16
#define KNOB_ROWS_MAX (SNAPSHOT_KNOBS + KNOB_ROWS_TRACKS)

typedef struct knob_rows {
    uint8_t count;             /* rows, headings included */
    uint8_t knobs;             /* knobs among them */
    int8_t row[KNOB_ROWS_MAX]; /* the place of a knob in the list, or -1 - track for a heading */
} knob_rows;

/* The rows of `list`; `only`: 0 for all tracks, else the track + 1. */
void knob_rows_of(knob_rows *rows, const knob_list *list, uint32_t only);
/* The place in the list of the knob of `row`, or -1 for a heading and for no row. */
int knob_rows_knob(const knob_rows *rows, uint32_t row);
/* The track of a heading. */
uint32_t knob_rows_heading(const knob_rows *rows, uint32_t row);
/* How many knobs stand before `row`. */
uint32_t knob_rows_position(const knob_rows *rows, uint32_t row);
/* The row of the knob at `at` of the list, or -1. */
int knob_rows_row(const knob_rows *rows, int at);
/* A bit for each track that has a knob in `list`. */
uint32_t knob_rows_tracks(const knob_list *list);

#endif
