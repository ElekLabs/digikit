/** @file
 *  <dk/chooser/logic.h>: the rules and the texts of the sample chooser and the sample picker, as pure functions: the sort order of rows, the split of a path, and the text of a pool row, an
 *  error and an INFO page. A call takes values and gives text or a number. There are no API calls and no state, so the host tests run them as they are
 *  (runtime/platform/ui/host/tests/picker.rs). Every function is an import of the system package (runtime/apps/ui-components/src/row_sort.c and sample_text.c), so a module carries no copy.
 *  Text buffers always end with a NUL, and no text runs past its buffer. Text and path helpers: <dk/core/text.h> and <dk/core/path.h>.
 */
#ifndef DK_CHOOSER_LOGIC_H
#define DK_CHOOSER_LOGIC_H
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
 * Tells if row `a` sorts before row `b`. Folders come first, then names without regard to case, then the bytes of the names, so the order is total.
 * @param a the first row
 * @param b the second row
 * @return 1 when `a` sorts before `b`, else 0
 * @since 0.20.7
 */
int dk_chooser_row_before(const dk_chooser_row *a, const dk_chooser_row *b);

/**
 * Puts a row in a sorted table that keeps the first `cap` rows in sort order. After the call, rows[idx[0..*n-1]] is sorted.
 * @param rows the rows of the table
 * @param idx the sort order: indexes into `rows`
 * @param n the rows in the table now; the call updates it
 * @param cap the most rows the table holds
 * @param r the row to put in
 * @return 1 when `r` is kept; 0 when it sorts after a full table
 * @since 0.20.7
 */
int dk_chooser_row_insert(dk_chooser_row *rows, uint8_t *idx, int *n, int cap,
                          const dk_chooser_row *r);

/**
 * Splits a root-relative path into its folder and its file name: "a/b/k.wav" gives folder "a/b" and name "k.wav". A file at the root gives the folder "".
 * @param path the path
 * @param dir the buffer for the folder
 * @param dir_cap the size of `dir` in bytes
 * @param leaf the buffer for the file name
 * @param leaf_cap the size of `leaf` in bytes; a name that does not fit gives "" (the cursor then has no file to find)
 * @return 1 when it is split; 0 when the path is empty or its folder does not fit `dir_cap` (nothing is written then)
 * @since 0.20.7
 */
int dk_chooser_split(const char *path, char *dir, uint32_t dir_cap, char *leaf, uint32_t leaf_cap);

/**
 * Finds the file row called `name` in a sorted table.
 * @param rows the rows of the table
 * @param idx the sort order: rows[idx[0..n-1]] is sorted
 * @param n the rows in the table
 * @param name the name to find; it is compared by bytes, with no case folding
 * @return the sorted index of the row, or -1 when there is none (a folder is never found)
 * @since 0.20.7
 */
int dk_chooser_row_find(const dk_chooser_row *rows, const uint8_t *idx, int n, const char *name);

/**
 * Tells if the code that a listing ended with says its folder is gone. That is DK_E_NOT_FOUND. On the Digitakt II (with Drive) the open of a folder that does not exist fails with
 * that code. On the Digitone II and the Syntakt (the store) a folder that no file lives under ends in it too, except the virtual root `samples`, which then lists empty. A folder that
 * exists and holds nothing lists empty on both.
 * @param code the code the listing ended with
 * @return 1 when the folder is gone, else 0
 * @since 0.20.7
 */
int dk_chooser_dir_gone(int code);

/**
 * Tells if YES on a pool slot of this status selects it. A slot that holds a sample, or is on its way to hold one (queued, loading, ready), can be selected. An empty slot and an error
 * have nothing to select.
 * @param status the status of the slot (DK_SAMPLE_*, or a negative error code)
 * @return 1 when the slot can be selected, else 0
 * @since 0.20.7
 */
int dk_sample_pool_selectable(int status);

/**
 * Tells if the side panel of a slot of this status offers REPLACE. A slot in use offers it: any status but unused, errors too.
 * @param status the status of the slot (DK_SAMPLE_*, or a negative error code)
 * @return 1 when REPLACE is offered, else 0
 * @since 0.20.7
 */
int dk_sample_pool_replaceable(int status);

/**
 * Writes the tail of a pool row for an error code.
 * @param out the buffer; it holds 20 bytes. The text is 16 characters at most
 * @param code an error code (DK_SAMPLE_E_*)
 * @since 0.20.7
 */
void dk_sample_pool_err_tail(char *out, int code);

/**
 * Writes the INFO text for an error code.
 * @param out the buffer; it holds 32 bytes
 * @param code an error code (DK_SAMPLE_E_*)
 * @since 0.20.7
 */
void dk_sample_pool_err_info(char *out, int code);

/**
 * Writes the second line of the dialog for a load that ended in an error. The dialog cuts it to about 25 characters. A pool that is too small for the file says what it needs and what it
 * has: "NEED 3.1M MAX 1.2M". With `free_frames` below 0 it says only "NEED 3.1M". Another error, or a TOO BIG with no size, gives the INFO text of `dk_sample_pool_err_info`.
 * @param out the buffer; it holds 32 bytes
 * @param code the error code (DK_SAMPLE_E_*)
 * @param need_bytes the size of the file in bytes; 0 when unknown
 * @param free_frames the result of `dk_sample_pool_free` (mono frames); below 0 when unknown
 * @since 0.20.7
 */
void dk_sample_pool_fail_text(char *out, int code, uint32_t need_bytes, int32_t free_frames);

/** The size of the first version of `dk_sample_pool_state`: the least `size` a state may have. Never changes. */
#define DK_SAMPLE_POOL_STATE_SIZE_V1                                                               \
    (offsetof(dk_sample_pool_state, channels) + sizeof(((dk_sample_pool_state *)0)->channels))

/** What the pool says of one entry: the input of `dk_sample_pool_cell`. Plain data. It crosses into the system package, so `size` comes first: make it with `dk_sample_pool_state_init`. */
typedef struct dk_sample_pool_state {
    uint32_t size; /**< bytes of this struct, written by `dk_sample_pool_state_init` */
    int32_t
        status; /**< the pool status: 0 unused, 1 queued, 2 loading, 3 ready, below 0 an error */
    const char *name;                /**< the file name of the entry; may be "" or NULL */
    uint32_t frames, rate, channels; /**< the format of a ready entry */
} dk_sample_pool_state;

/**
 * Makes a pool state: its `size` is set, the status is unused, the name is NULL and the format is 0.
 * @return the state to fill
 * @since 0.20.7
 */
static inline dk_sample_pool_state dk_sample_pool_state_init(void)
{
    dk_sample_pool_state s = {(uint32_t)sizeof(dk_sample_pool_state), 0, NULL, 0, 0, 0};
    return s;
}

/**
 * Writes the cell of a pool entry: every column in one place. An unused entry is "03 -". The tails are `QUEUED`, `LOADING...`, `S 1.2s` or `M 1.2s`, and for an error the tail of its code
 * (`dk_sample_pool_err_tail` reads the same table as the INFO text).
 * @param out the cell
 * @param index the entry, as the SMP knob shows it (0 to 15)
 * @param current 1 when the SMP value points at the entry: it shows as '>' after the number. This is an input of the flow, not of the pool
 * @param state what the pool says of the entry, made by `dk_sample_pool_state_init`; a `size` below the first version is refused and the cell is written empty
 * @since 0.20.7
 */
void dk_sample_pool_cell(dk_chooser_cell *out, int32_t index, int32_t current,
                         const dk_sample_pool_state *state);

/** The size of the first version of `dk_sample_slot_info`: the least `size` a slot info may have. Never changes. */
#define DK_SAMPLE_SLOT_INFO_SIZE_V1                                                                \
    (offsetof(dk_sample_slot_info, path) + sizeof(((dk_sample_slot_info *)0)->path))

/** What the INFO page of a pool slot shows. Plain data. The module reads the pool into it (in its `count` callback, which every draw calls first, because a slot goes from LOADING to READY
 *  while INFO is open) and the package makes the lines. `size` comes first: make it with `dk_sample_slot_info_init`. */
typedef struct dk_sample_slot_info {
    uint32_t size; /**< bytes of this struct, written by `dk_sample_slot_info_init` */
    int32_t index; /**< the slot, as the SMP knob shows it */
    int32_t
        status; /**< the pool status: 0 unused, 1 queued, 2 loading, 3 ready, below 0 an error */
    uint32_t frames; /**< the length of a ready sample in frames */
    uint32_t
        rate; /**< its sample rate in Hz; 0 when the format could not be read (the format lines are then left out) */
    uint32_t channels; /**< its channels: 2 is stereo, any other is mono */
    const char *path;  /**< the path of the slot's file; may be "" or NULL */
} dk_sample_slot_info;

/**
 * Makes a slot info: its `size` is set, the status is unused, the path is NULL and the rest is 0.
 * @return the info to fill
 * @since 0.20.7
 */
static inline dk_sample_slot_info dk_sample_slot_info_init(void)
{
    dk_sample_slot_info s = {(uint32_t)sizeof(dk_sample_slot_info), 0, 0, 0, 0, 0, NULL};
    return s;
}

/**
 * Counts the INFO lines of a slot. They are the slot number, the name and the path (when there is one), the format and the length (when the slot is ready), and the state or the error.
 * @param info the slot, made by `dk_sample_slot_info_init`; NULL, or a `size` below the first version, is refused and gives 0
 * @return the number of lines
 * @since 0.20.7
 */
uint32_t dk_sample_slot_info_count(const dk_sample_slot_info *info);

/**
 * Writes one INFO line of a slot. A line is at most DK_SAMPLE_INFO_LINE bytes. It is cut to `cap` and ends with a NUL.
 * @param info the slot, as for `dk_sample_slot_info_count`
 * @param i the line, from 0; a line below `dk_sample_slot_info_count` has text, any other gives ""
 * @param out the buffer; with `cap` 0 nothing is written
 * @param cap the size of `out` in bytes
 * @since 0.20.7
 */
void dk_sample_slot_info_line(const dk_sample_slot_info *info, uint32_t i, char *out, uint32_t cap);

/**
 * Counts the INFO lines of a file in a folder listing: its name, its path and, when the size is known, its size.
 * @param entry the row of the file; NULL gives 0
 * @return the number of lines: 3 with a size, 2 without
 * @since 0.20.7
 */
uint32_t dk_sample_file_info_count(const dk_chooser_row *entry);

/**
 * Writes one INFO line of a file: the name, the path (the folder and the name joined) or "SIZE 1234 BYTES". It is cut to `cap` and ends with a NUL.
 * @param entry the row of the file
 * @param dir the folder the row is in, without a slash at its end ("" for the root)
 * @param i the line, from 0; a line below `dk_sample_file_info_count` has text, any other gives ""
 * @param out the buffer; with `cap` 0 nothing is written
 * @param cap the size of `out` in bytes
 * @since 0.20.7
 */
void dk_sample_file_info_line(const dk_chooser_row *entry, const char *dir, uint32_t i, char *out,
                              uint32_t cap);
#endif
