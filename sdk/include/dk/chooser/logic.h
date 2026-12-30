/**
 * @file dk/chooser/logic.h
 *
 * The chooser logic functions sort folder rows and make the texts of the sample chooser and the sample picker.
 *
 * Use them when you draw your own sample list. You give values and buffers, and you get text or a number. The functions keep no state.
 * Each text ends with a NUL and stays inside its buffer. Path and text functions are in <dk/core/path.h> and <dk/core/text.h>.
 */
#ifndef DK_CHOOSER_LOGIC_H
#define DK_CHOOSER_LOGIC_H
/* For maintainers: every function is an import of the system package (runtime/apps/ui-components/src/row_sort.c and sample_text.c). The host tests run them
   (runtime/platform/ui/host/tests/picker.rs). On the Digitakt II (with Drive) the open of a folder that does not exist fails with DK_E_NOT_FOUND; on the Digitone II and the Syntakt (the store)
   a folder that no file is under ends in it too. */
#include <stddef.h>
#include <stdint.h>
#include <dk/chooser/cell.h>

#define DK_CHOOSER_ROWS 128 /**< rows kept in a folder */
#define DK_CHOOSER_PATH 256 /**< a path buffer; the public path limit is 255 bytes */
#define DK_CHOOSER_TEXT 23  /**< characters of a row (DK_UI_ROW - 1) */
#define DK_SAMPLE_INFO_LINE                                                                        \
    DK_CHOOSER_PATH /**< bytes of one INFO line: it can hold a full path with its NUL */

/** One row of a folder listing. Plain data. */
typedef struct dk_chooser_row {
    char name[DK_CHOOSER_NAME]; /**< the file or folder name */
    uint32_t size;              /**< the size of a file in bytes; 0 when unknown */
    uint8_t dir;                /**< 1 for a folder */
} dk_chooser_row;

/**
 * Puts a row into a sorted table that keeps the first `cap` rows. Folders come first, then names without regard to case.
 * After the call, `rows[idx[0]]` to `rows[idx[*n - 1]]` are in order.
 * @param rows the rows of the table; `cap` entries of your memory
 * @param idx the order: indexes into `rows`, `cap` entries
 * @param n the number of rows in the table; the call updates it
 * @param cap the size of the table, at most 256
 * @param r the row to put in; the call copies it
 * @return 1 when the table keeps `r`; 0 when the table is full and `r` comes after all its rows
 * @since 0.20.7
 */
int dk_chooser_row_insert(dk_chooser_row *rows, uint8_t *idx, int *n, int cap,
                          const dk_chooser_row *r);

/**
 * Finds a file row by name in a sorted table.
 * @param rows the rows of the table
 * @param idx the order of the rows
 * @param n the number of rows
 * @param name the name to find; upper and lower case must match
 * @return the position in `idx`, or -1 when there is no file with this name (folders do not count)
 * @since 0.20.7
 */
int dk_chooser_row_find(const dk_chooser_row *rows, const uint8_t *idx, int n, const char *name);

/**
 * Tells if a file listing ended because its folder is gone (`DK_E_NOT_FOUND`). A folder that exists and is empty does not end so.
 * The virtual root `samples` with no files lists as empty.
 * @param code the code the listing ended with
 * @return 1 when the folder is gone, else 0
 * @since 0.20.7
 */
int dk_chooser_dir_gone(int code);

/**
 * Tells if YES on a pool slot selects it: true for a slot with a sample that is queued, loading or ready.
 * @param status the status of the slot (`DK_SAMPLE_*`, or a negative error code)
 * @return 1 when the slot can be selected, else 0
 * @since 0.20.7
 */
int dk_sample_slot_selectable(int status);

/**
 * Tells if the side panel of a slot offers REPLACE: true for each status but unused, errors too.
 * @param status the status of the slot (`DK_SAMPLE_*`, or a negative error code)
 * @return 1 when REPLACE is offered, else 0
 * @since 0.20.7
 */
int dk_sample_slot_replaceable(int status);

/**
 * Writes the INFO text of a sample error code.
 * @param out a buffer of 32 bytes
 * @param code an error code (`DK_SAMPLE_E_*`)
 * @since 0.20.7
 */
void dk_sample_slot_err_info(char *out, int code);

/**
 * Writes the second line of the message for a load that failed. For a file that is too big it writes "NEED 3.1M MAX 1.2M".
 * For all other errors, or without a file size, it writes the text of `dk_sample_slot_err_info`. The message window shows about 25 characters.
 * @param out a buffer of 32 bytes
 * @param code the error code (`DK_SAMPLE_E_*`)
 * @param need_bytes the size of the file in bytes; 0 when unknown
 * @param free_frames the result of `dk_sample_pool_free`, in mono frames; below 0 when unknown (then there is no "MAX" part)
 * @since 0.20.7
 */
void dk_sample_slot_fail_text(char *out, int code, uint32_t need_bytes, int32_t free_frames);

/** The smallest `size` that `dk_sample_slot_state` can have. */
#define DK_SAMPLE_SLOT_STATE_SIZE_V1                                                               \
    (offsetof(dk_sample_slot_state, channels) + sizeof(((dk_sample_slot_state *)0)->channels))

/** The state of one pool slot, the input of `dk_sample_slot_cell`. Make it with `dk_sample_slot_state_init`. */
typedef struct dk_sample_slot_state {
    uint32_t size; /**< the size of this struct in bytes; do not change it */
    int32_t
        status; /**< the pool status: 0 unused, 1 queued, 2 loading, 3 ready, below 0 an error */
    const char *name; /**< the file name of the entry; may be "" or NULL */
    /** `frames`, `rate` and `channels`: the format of a ready entry */
    uint32_t frames, rate, channels;
} dk_sample_slot_state;

/**
 * Returns a slot state with `size` set, status unused, no name and no format.
 * @return the state to fill
 * @since 0.20.7
 */
static inline dk_sample_slot_state dk_sample_slot_state_init(void)
{
    dk_sample_slot_state s = {(uint32_t)sizeof(dk_sample_slot_state), 0, NULL, 0, 0, 0};
    return s;
}

/**
 * Writes the chooser row of a pool slot. An unused slot shows the number and "-". The text at the right is "QUEUED", "LOADING...", "S 1.2s" (stereo),
 * "M 1.2s" (mono) or a short error text. `DK_SAMPLE_UNAVAILABLE` shows no text at the right.
 * @param out the row to write
 * @param index the slot, 0 to 15
 * @param current not 0 when your machine uses this slot: the row shows '>' after the number
 * @param state the slot, from `dk_sample_slot_state_init`; when it is NULL or its `size` is too small, the row is empty
 * @since 0.20.7
 */
void dk_sample_slot_cell(dk_chooser_cell *out, int32_t index, int32_t current,
                         const dk_sample_slot_state *state);

/** The smallest `size` that `dk_sample_slot_info` can have. */
#define DK_SAMPLE_SLOT_INFO_SIZE_V1                                                                \
    (offsetof(dk_sample_slot_info, path) + sizeof(((dk_sample_slot_info *)0)->path))

/**
 * What the INFO page of a pool slot shows. Make it with `dk_sample_slot_info_init` and fill it from the pool.
 * Read the pool again for each draw: a slot can go from loading to ready while the page is open.
 */
typedef struct dk_sample_slot_info {
    uint32_t size; /**< the size of this struct in bytes; do not change it */
    int32_t index; /**< the slot number that the page shows */
    int32_t
        status; /**< the pool status: 0 unused, 1 queued, 2 loading, 3 ready, below 0 an error */
    uint32_t frames; /**< the length of a ready sample in frames */
    uint32_t rate; /**< the sample rate in Hz; 0 when unknown (the page then has no format lines) */
    uint32_t channels; /**< its channels: 2 is stereo, any other is mono */
    const char *path;  /**< the path of the slot's file; may be "" or NULL */
} dk_sample_slot_info;

/**
 * Returns a slot info with `size` set, status unused, no path and all other fields 0.
 * @return the info to fill
 * @since 0.20.7
 */
static inline dk_sample_slot_info dk_sample_slot_info_init(void)
{
    dk_sample_slot_info s = {(uint32_t)sizeof(dk_sample_slot_info), 0, 0, 0, 0, 0, NULL};
    return s;
}

/**
 * Counts the INFO lines of a slot. The first line is the slot number. An unused slot then has "EMPTY". Another slot has its name and path, the format and length of a ready sample, and its state or error.
 * @param info the slot, from `dk_sample_slot_info_init`
 * @return the number of lines; 0 when `info` is NULL or its `size` is too small
 * @since 0.20.7
 */
uint32_t dk_sample_slot_info_count(const dk_sample_slot_info *info);

/**
 * Writes one INFO line of a slot, cut to `cap` and ended with a NUL.
 * @param info the slot, as for `dk_sample_slot_info_count`
 * @param i the line, from 0; a line past the count gives ""
 * @param out the buffer; `DK_SAMPLE_INFO_LINE` bytes hold any line
 * @param cap the size of `out` in bytes; with 0 nothing is written
 * @since 0.20.7
 */
void dk_sample_slot_info_line(const dk_sample_slot_info *info, uint32_t i, char *out, uint32_t cap);

/**
 * Counts the INFO lines of a file in a folder: the name, the path and, when the size is known, the size.
 * @param entry the row of the file
 * @return 3 with a size, 2 without; 0 when `entry` is NULL
 * @since 0.20.7
 */
uint32_t dk_sample_file_info_count(const dk_chooser_row *entry);

/**
 * Writes one INFO line of a file: the name, the path or "SIZE 1234 BYTES". It is cut to `cap` and ends with a NUL.
 * @param entry the row of the file
 * @param dir the folder of the row, with no "/" at its end; "" for the root
 * @param i the line, from 0; a line past the count gives ""
 * @param out the buffer
 * @param cap the size of `out` in bytes; with 0 nothing is written
 * @since 0.20.7
 */
void dk_sample_file_info_line(const dk_chooser_row *entry, const char *dir, uint32_t i, char *out,
                              uint32_t cap);
#endif
