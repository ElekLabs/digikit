/* <dk/chooser/cell.h>: one row of the sample chooser as the chooser view shows it (<dk/ui/controls/chooser_view.h>): plain data, a copy. The flow fills it for the rows of the window each frame; nothing
   points into the flow's storage after the call that filled it. */
#ifndef DK_CHOOSER_CELL_H
#define DK_CHOOSER_CELL_H
#include <stdint.h>

enum { DK_CHOOSER_NAME = 48 /* a leaf name, NUL included; a longer name is not shown */ };

/** One row of the chooser. The layout is frozen: the package writes this struct with its own size (`dk_sample_slot_cell`), so a field cannot be added or grow. */
typedef struct dk_chooser_cell {
    char left
        [4]; /* "03" or "03>" (the pool index, and '>' when the SMP value points here); "" for folders and files */
    char name[DK_CHOOSER_NAME]; /* the name; a pool entry that is empty shows "-" */
    char right[16];             /* the tail: "S 1.2s", "LOADING...", "!TOO BIG", the size "92K" */
} dk_chooser_cell;

_Static_assert(sizeof(dk_chooser_cell) == 68, "dk_chooser_cell is frozen");
#endif
