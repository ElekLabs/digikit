/**
 * @file dk/platform/table.h
 *
 * A table descriptor tells the runtime where the rows of a platform table are in the firmware.
 *
 * A platform module declares its tables with `[[table]]` in its module.toml. `patchkit apply` then writes the descriptors into the image, and the runtime reads them at boot. A module does not write a descriptor by hand.
 * All numbers are big-endian. */
#ifndef DK_PLATFORM_TABLE_H
#define DK_PLATFORM_TABLE_H
/* For maintainers: docs/plans/extensibility.md section 3.3; the layout is the runtime's (`dkrt-tables`, `TableDesc::parse`). patchkit writes one `dk_table_desc` per table, its columns and the zeroed row-state reserve
   (`capacity * 12` bytes), and lists the descriptors in the info entry `tables` (words: the count, then each address). */
#include <stdint.h>

#define DK_TABLE_MAGIC 0x444b5054u /**< 'DKPT' */

/** The tasks that read the rows while the UI task writes them. */
enum {
    DK_READ_TASK =
        1, /**< a task below the UI task: an interrupted read can still hold a row of a service, so those rows are freed later */
    DK_READ_UI = 2,       /**< the UI task: the writer runs in it, so no read is in progress */
    DK_READ_ABOVE_UI = 4, /**< a task above the UI task: a row is written with interrupts off */
    DK_READ_IRQ = 8       /**< an interrupt handler: a row is written with interrupts off */
};

enum { DK_TABLE_SHARED = 1 }; /**< more than one service uses rows of the table */

/** One column: a firmware array with one value for each row. */
typedef struct dk_table_column {
    void *
        base; /**< the address of row 0, or 0 when the column has no memory and the `fill` and `vacate` functions write it */
    uint16_t stride; /**< the bytes of one row */
    uint16_t
        vacant_row; /**< the signed distance in rows from row 0 to the row that holds the value of an empty row. Negative: before the table. 0x8000: there is no such row, and `vacant_word` is repeated */
    uint32_t vacant_word; /**< the value of an empty row, when `vacant_row` is 0x8000 */
} dk_table_column;        /* 12 bytes */

/** The description of a table: its name, its size and the columns that hold its rows. */
typedef struct dk_table_desc {
    uint32_t magic;    /**< DK_TABLE_MAGIC */
    uint32_t name;     /**< the hash of the name of the table, for example "key_subscribers" */
    uint16_t capacity; /**< the number of rows, from the device's limits */
    uint16_t first;    /**< the firmware's number of row 0 */
    uint8_t readers;   /**< DK_READ_* bits */
    uint8_t
        ncolumns; /**< the number of columns. The first column is the one that the firmware reads to find a row: a fill writes it last and a vacate clears it first */
    uint8_t flags; /**< DK_TABLE_SHARED or 0 */
    uint8_t
        grace; /**< the number of UI passes before the rows of a removed service are freed; 0 when no task reads them */
    int32_t (*fill)(
        uint32_t number,
        const void *
            bytes); /**< 0: the runtime copies the columns; else this call writes the whole row and returns 0 or a negative error */
    void (*vacate)(uint32_t number); /**< 0: the runtime copies the empty values */
    const dk_table_column *columns;  /**< `ncolumns` columns */
    void *state; /**< capacity * 12 bytes of zeroed RAM for the state of the rows */
} dk_table_desc; /* 32 bytes, then 12 for each column */

#endif
