/* Pure functions of the chooser and the on-device sample picker: row sort order and the text of pool rows (text and paths: core/text.h, core/path.h). No API calls and no statics, so the
   host tests run them as they are (runtime/platform/ui/host/tests/picker.rs). Text buffers are always NUL-terminated. */
#ifndef DK_CHOOSER_LOGIC_H
#define DK_CHOOSER_LOGIC_H
#include <stdint.h>

#define DK_CHOOSER_ROWS 128 /* rows kept per folder */
#define DK_CHOOSER_NAME 48  /* a leaf name, NUL included; a longer name is not shown */
#define DK_CHOOSER_PATH 256 /* path buffer; the public path limit is 255 bytes */
#define DK_CHOOSER_TEXT 23  /* characters of a row (DK_UI_ROW - 1) */

typedef struct dk_chooser_row {
    char name[DK_CHOOSER_NAME];
    uint32_t size;
    uint8_t dir; /* 1: folder */
} dk_chooser_row;

/* 1 when a sorts before b: folders first, then names without regard to case, then the bytes (so the order is total). */
int dk_chooser_row_before(const dk_chooser_row *a, const dk_chooser_row *b);
/* Keeps the first `cap` rows in sort order. rows[idx[0..*n-1]] is sorted. 1 when r is kept, 0 when it sorts after a full table. */
int dk_chooser_row_insert(dk_chooser_row *rows, uint8_t *idx, int *n, int cap,
                          const dk_chooser_row *r);

/* The folder and the file name of a root-relative path: "a/b/k.wav" gives dir "a/b", leaf "k.wav" (a file at the root gives dir ""). 0 when the path is empty or its folder does not
   fit dir_cap (nothing is written then); a file name that does not fit leaf_cap gives leaf "" (the cursor then has no file to find). */
int dk_chooser_split(const char *path, char *dir, uint32_t dir_cap, char *leaf, uint32_t leaf_cap);
/* The sorted index of the file row called `name` (the bytes, no case folding), or -1. rows[idx[0..n-1]] is sorted. */
int dk_chooser_row_find(const dk_chooser_row *rows, const uint8_t *idx, int n, const char *name);
/* 1 when the code a listing ended with says that its folder is gone: DK_E_NOT_FOUND. Read from the providers (runtime/core/src/rs/src/package/files.rs and storage/): on the
   Digitakt II (+Drive) the open of a folder that does not exist fails with E_NOT_FOUND; on the Digitone II and the Syntakt (the store) a folder that no file lives under ends
   in E_NOT_FOUND too (DirectoryCollector::finish), except the virtual root `samples`, which then lists empty. A folder that exists and holds nothing lists empty on both. */
int dk_chooser_dir_gone(int code);

/* 1 when YES on a pool slot of this status selects it: it holds a sample or is on its way to hold one (queued, loading, ready). An empty slot and an error have nothing to select. */
int dk_sample_pool_selectable(int status);
/* 1 when the side panel of a slot of this status offers REPLACE: the slot is in use (any status but unused, errors too). */
int dk_sample_pool_replaceable(int status);

/* The tail of a pool row for an error code (a DK_SAMPLE_E_*), 14 characters at most; out holds 20 bytes. */
void dk_sample_pool_err_tail(char *out, int code);
/* The INFO text for an error code; out holds 32 bytes. */
void dk_sample_pool_err_info(char *out, int code);

/* The second line of the dialog for a load that ended in an error (out holds 32 bytes; the dialog cuts it to about 25 characters). A pool that is too small for the file
   says what it needs and what it has: "NEED 3.1M MAX 1.2M" (need_bytes: the file's size, 0 when unknown; free_frames: dk_sample_pool_free, below 0 when unknown, then
   only "NEED 3.1M"). Another error, or a TOO BIG with no size, gives the INFO text of dk_sample_pool_err_info. */
void dk_sample_pool_fail_text(char *out, int code, uint32_t need_bytes, int32_t free_frames);

/* What a row of the chooser is doing. The flow sets it; the screen shows it (sdk/src/chooser/screen.h). */
enum {
    DK_CHOOSER_MARK_NONE = 0,
    DK_CHOOSER_MARK_LOADING = 1, /* a sample is queued or loading for the row */
    DK_CHOOSER_MARK_ERROR = 2,   /* the row's load failed */
    DK_CHOOSER_MARK_FOLDER = 3   /* the row is a folder */
};

/* One row as the screen shows it: plain data, a copy (the screen asks for the rows of its window each frame; nothing points into the flow's storage after the call that filled it). */
typedef struct dk_chooser_cell {
    char left
        [4]; /* "03" or "03>" (the pool index, and '>' when the SMP value points here); "" for folders and files */
    char name[DK_CHOOSER_NAME]; /* the name; a pool entry that is empty shows "-" */
    char right[16];             /* the tail: "S 1.2s", "LOADING...", "!TOO BIG", the size "92K" */
    uint8_t mark;               /* a DK_CHOOSER_MARK_*: what the row is doing */
    uint8_t current; /* 1 when the SMP value points at the row (also shown as '>' in `left`) */
} dk_chooser_cell;

/* What the pool says of one entry. Pure input of `dk_sample_pool_cell`; later states (a sample held while another waits) join here as fields. */
typedef struct dk_sample_pool_state {
    int32_t
        status; /* sample_pool_status: 0 unused, 1 queued, 2 loading, 3 ready, below 0 an error */
    const char *name;                /* the file name of the entry; may be "" or NULL */
    uint32_t frames, rate, channels; /* the format of a ready entry */
} dk_sample_pool_state;

/* The cell of pool entry `index` (the number the SMP knob shows, 0 to 15) in the state `state`: every column and the mark in one place. `current` is a flow input (the SMP value points at the entry), not pool state.
   An unused entry is "03 -". The tails are `QUEUED`, `LOADING...`, `S 1.2s` or `M 1.2s`, and for an error the tail of its code (`dk_sample_pool_err_tail` reads the same table as the INFO text). A pure function. */
void dk_sample_pool_cell(dk_chooser_cell *out, int32_t index, int32_t current,
                         const dk_sample_pool_state *state);
#endif
