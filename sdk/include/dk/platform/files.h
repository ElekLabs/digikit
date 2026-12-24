/**
 * @file dk/platform/files.h
 *
 * The file functions list the folders of the digikit store and of the samples, and write and delete files.
 *
 * Use them to let the user browse files, or to save a file from your module. Call `dk_files_open` in `init`, then give the `dk_files` handle to each `dk_files_*` call (<dk/runtime/gen/imports.h>).
 * There are two roots. `DK_FILES_STORE` is the digikit store. `DK_FILES_SAMPLES` holds the samples: the `samples/` folder of the store on the Digitone II and the Syntakt, and the +Drive on the Digitakt II.
 *
 * To list a folder, call `dk_files_list`, then call `dk_files_poll` for one entry at a time. These calls run in the UI task and do not wait for the card.
 * To write a file, call `dk_files_create`, `dk_files_write` and `dk_files_close` in an I/O step (`dk_io_post`). The new file is in the store only after `dk_files_close` returns 0.
 *
 * Limits: there is one write session at a time, for all modules and for file uploads from the computer. There are at most two folder listings at a time, for all modules. */
#ifndef DK_FILES_H
#define DK_FILES_H
#include <dk/core/module.h>
#define DK_FILES_SAMPLES 1u
#define DK_FILES_STORE 2u
#define DK_FILE_FILE 1u
#define DK_FILE_DIRECTORY 2u
#define DK_FILE_SIZE_VALID 1u
#define DK_FILE_HASH_VALID 2u
#define DK_FILE_HASH_NONE 0u
#define DK_FILE_HASH_SHA256 1u
#define DK_FILE_HASH_ELEKTRON32 2u
#define DK_FILES_PENDING 0
#define DK_FILES_ROW 1
#define DK_FILES_END 2
/** One entry of a folder listing. */
typedef struct dk_file_entry {
    uint32_t kind; /**< `DK_FILE_FILE` or `DK_FILE_DIRECTORY` */
    uint32_t
        flags; /**< `DK_FILE_SIZE_VALID` and `DK_FILE_HASH_VALID`; only `DK_FILE_SIZE_VALID` for a file without a hash. 0 for a folder, and for a file whose data cannot be read. */
    uint32_t
        size_bytes; /**< the size of the file in bytes, with `DK_FILE_SIZE_VALID`. For a sample on the Digitakt II it includes the 16 bytes that the firmware adds after each file */
    uint32_t
        hash_kind; /**< `DK_FILE_HASH_ELEKTRON32` for an entry with a hash, else `DK_FILE_HASH_NONE`; `DK_FILE_HASH_SHA256` is not used */
    uint8_t hash
        [32]; /**< with `DK_FILE_HASH_VALID`: the 32-bit content hash in bytes 0 to 3, high byte first; the other bytes are 0 */
    uint8_t path
        [256]; /**< the path from the root: the listed folder, "/" and the name; in the root only the name. Ended by NUL. */
} dk_file_entry;
_Static_assert(sizeof(dk_file_entry) == 304, "dk_file_entry layout");
_Static_assert(__builtin_offsetof(dk_file_entry, path) == 48, "dk_file_entry path");

/* For maintainers: the write calls are runtime/core/src/rs/src/storage/sdk_files.rs; the commit is the store's two-header scheme (docs/design/digikit-store.md). The DT2 samples root is written by
   core/plusdrive-write through the firmware's own file code, and a replace there is a delete and a rename of a finished file that the next boot completes or drops. */

/* The write calls ignore the handle today: the runtime takes the owner from the I/O job. Listing ticket numbers that run out give -13 until a restart. */
#include <dk/core/status.h>

#define DK_FILE_REPLACE 1u /**< dk_files_create flag: replace an existing file atomically */
/** dk_files_create flag: `dk_files_close` checks the file, and `dk_files_commit` or the runtime puts it in the store later */
#define DK_FILE_DEFER 2u
/** The pending files at most. With 16 pending files, or when a new file would bring the pending data above 16 MiB, the next `dk_files_create` with DK_FILE_DEFER commits them all. */
#define DK_FILE_PENDING_MAX 16u
#define DK_FILE_E_BUSY DK_E_BUSY
#define DK_FILE_E_EXISTS DK_E_EXISTS
#define DK_FILE_E_CONTEXT DK_E_CONTEXT
#define DK_FILE_E_PATH DK_E_PATH
#define DK_FILE_E_FULL DK_E_FULL
#define DK_FILE_E_STATE DK_E_STATE
#define DK_FILE_E_OFFSET DK_E_OFFSET
#define DK_FILE_E_LENGTH DK_E_LENGTH
#define DK_FILE_E_HASH DK_E_HASH
#define DK_FILE_E_WRITE DK_E_WRITE
#define DK_FILE_E_NOFILE DK_E_NOFILE
#define DK_FILE_E_FILE_IN_USE DK_E_FILE_IN_USE
#endif
