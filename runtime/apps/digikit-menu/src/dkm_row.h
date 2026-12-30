/* dkm_row.h: one row of a page of the DIGIKIT menu, as Rust decides it and rows_screen.h draws it. A row with no value is a note: its text takes the whole width. Hand-written. */
#ifndef DKM_ROW_H
#define DKM_ROW_H
#include <stdint.h>

enum { DKM_ROW_LABEL = 48, DKM_ROW_VALUE = 52 };

typedef struct dkm_row {
    char label[DKM_ROW_LABEL];
    char value[DKM_ROW_VALUE];
    uint32_t level, max; /* a bar of `level` in `max` when `max` is not 0 */
} dkm_row;

#endif
