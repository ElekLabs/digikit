/**
 * @file dk/chooser/cell.h
 *
 * A chooser cell is the text of one row of the chooser view.
 *
 * Use it when you fill a row for <dk/chooser/chooser.h> or <dk/ui/controls/chooser_view.h>. You write the three texts; the view copies them before the next call.
 */
#ifndef DK_CHOOSER_CELL_H
#define DK_CHOOSER_CELL_H
#include <stdint.h>

enum {
    DK_CHOOSER_NAME =
        48 /**< the longest file or folder name with its NUL; the chooser does not show a longer name */
};

/* For maintainers: the layout is frozen: the system package writes this struct with its own size (`dk_sample_slot_cell`). */
/** One row of the chooser. */
typedef struct dk_chooser_cell {
    char left
        [4]; /**< the slot number, then '>' when it is the current slot ("03>"); "" for folders and files */
    char name[DK_CHOOSER_NAME]; /**< the name; an empty slot shows "-" */
    char right
        [16]; /**< the text at the right: for example "S 1.2s", "LOADING...", "!TOO BIG" or "92K" */
} dk_chooser_cell;

_Static_assert(sizeof(dk_chooser_cell) == 68, "dk_chooser_cell is frozen");
#endif
