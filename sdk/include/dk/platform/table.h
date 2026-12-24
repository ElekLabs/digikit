/* <dk/platform/table.h>: the descriptor of a platform table (docs/plans/extensibility.md, section 3.3). Hand-written; the layout is the runtime's (`dkrt-tables`, `TableDesc::parse`).

   A platform module declares each table it has with `[[table]]` in its module.toml; `patchkit apply` writes one `dk_table_desc` per table, the columns behind it and the
   zeroed row-state reserve (`capacity * 12` bytes) into the image, and lists the descriptors in the info entry `tables` (the words: the count, then the address of each descriptor).
   The runtime binds every descriptor at boot. All numbers are big endian, as flashed. A platform module does not write descriptors by hand. */
#ifndef DK_PLATFORM_TABLE_H
#define DK_PLATFORM_TABLE_H
#include <stdint.h>

#define DK_TABLE_MAGIC 0x444b5054u /* 'DKPT' */

/* The tasks that read the rows while the UI task writes them (the `CTX_*` classes of the hook contexts). */
enum {
    DK_READ_TASK =
        1, /* a task below the UI task: a preempted read may hold a row pointer into a service, so a service's rows wait the grace */
    DK_READ_UI = 2,       /* the UI task: the writer runs in it, so no read is in progress */
    DK_READ_ABOVE_UI = 4, /* a task above the UI task: the row is written with interrupts masked */
    DK_READ_IRQ = 8       /* an interrupt handler: the same */
};

enum { DK_TABLE_SHARED = 1 }; /* several services claim rows of the table */

/* One column: a firmware array indexed by the firmware's number of the row. */
typedef struct dk_table_column {
    void *
        base; /* the address of row 0 of the table (the row of number `first`); 0: the column has no memory of its own (the table's fill and vacate functions write it) */
    uint16_t stride; /* bytes of one row in the column */
    uint16_t
        vacant_row; /* rows from row 0 to the row of the array that holds the vacant value (the gap, template or fallback row of the image), as a signed halfword:
                            below the table it is negative. 0x8000: no such row, the vacant value is `vacant_word` repeated through the column's bytes */
    uint32_t vacant_word; /* the vacant value, when `vacant_row` is 0x8000 */
} dk_table_column;        /* 12 bytes */

typedef struct dk_table_desc {
    uint32_t magic; /* DK_TABLE_MAGIC */
    uint32_t
        name; /* the hash of the table's name, e.g. "key_subscribers" (`dkheader::keys::name_hash`) */
    uint16_t capacity; /* rows: the device's `[limits]` value, which patchkit writes */
    uint16_t first;    /* the firmware's number of row 0 */
    uint8_t readers;   /* DK_READ_* */
    uint8_t
        ncolumns; /* a fill writes the content and publishes last (the columns backwards: the first column is the one the firmware reads to find the row); a vacate
                          unpublishes first and then clears (the columns forwards) */
    uint8_t flags; /* DK_TABLE_SHARED */
    uint8_t
        grace; /* UI passes between a service's `remove_owner` and the free of its rows; 0 with no task reader */
    int32_t (*fill)(
        uint32_t number,
        const void *
            bytes); /* 0: the runtime copies the columns. Else one call writes the whole row: 0 or a negative status */
    void (*vacate)(uint32_t number); /* 0: the runtime copies the vacant values */
    const dk_table_column *columns;  /* `ncolumns` columns */
    void *state; /* capacity * 12 bytes of zeroed RAM for the row states, reserved by patchkit */
} dk_table_desc; /* 32 bytes, then 12 for each column */

#endif
