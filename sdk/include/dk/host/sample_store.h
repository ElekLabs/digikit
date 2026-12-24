/**
 * @file dk/host/sample_store.h
 *
 * The sample store is the table of a platform host that keeps sample data for the voices that it plays.
 *
 * Use it in a service that loads samples into a DSP host; a module uses <dk/sample/pool.h>. It is the `samples` part of the DSP host table (<dk/host/dsp_host.h>).
 * The host owns the memory: one heap for all voice types, and one pool of `entries` records for each type. Your service decides which file goes into which entry.
 * Load a sample with `reserve`, then `write` until all frames are written, then `publish`.
 *
 * Rules for all calls:
 * - Call them in the UI task. They do not block.
 * - A call returns `DK_OK`, `DK_SS_LOADING`, or a negative `DK_E_*` code. On `DK_SS_LOADING`, call again with the same arguments.
 * - The host has one command in flight, shared with other traffic. A call during another command returns `DK_SS_LOADING` and changes nothing.
 * - `owner` is the id that installed the voice type (`dk_voice_install.owner`). 0 is refused with `DK_E_FORMAT`, and an unknown owner with `DK_E_NOT_FOUND`.
 * - While the type installs, calls return `DK_SS_LOADING`. After `retire` of the type, the owner is unknown.
 * - A caller that stops to call again does not block other calls.
 */
#ifndef DK_HOST_SAMPLE_STORE_H
#define DK_HOST_SAMPLE_STORE_H
/* For maintainers: hand-written. core/peer-audio is the first host (runtime/platform/peer-audio). The samples service finds the table through `dsp_host`; it is no `[[info]]` table of its own.
   The Rust mirror is `dkrt_sdk::sample_store` (runtime/core/sdk), and a host test checks that both layouts agree. The pool is one table for each module, as on SHARC.
   New fields go only at the end of dk_sample_store_v1; `size` says how many bytes the host wrote, and a consumer needs the same major and at least the minor it knows.
   Layout, with P the size of a pointer: magic 0, major 4, minor 6, size 8, entries 12, flags 14, heap_bytes 16, chunk_frames 20, ctx 24, reserve 24+P, write 24+2P, publish 24+3P,
   clear 24+4P, free 24+5P, epoch 24+6P, size 24+7P. */

#include <stdint.h>
#include <dk/core/status.h>

#define DK_SAMPLE_STORE_NAME                                                                       \
    "sample_store" /**< the name of the info table; its hash is the FNV-1a of these bytes */
#define DK_SS_MAGIC 0x444b5353u /**< 'DKSS' */
#define DK_SS_MAJOR 1
#define DK_SS_MINOR 2
#define DK_SS_LOADING                                                                              \
    1 /**< the status of a call that is not finished (the value of DKRT_LOADING in <dkrt.h>) */

#define DK_SS_STEREO 0x1u /**< the host keeps stereo; without it, a write mixes stereo to mono */

/**
 * The sample pool of a peer voice. A voice that reads samples exports it as the global const `<prefix>_pool`, beside its `<prefix>_desc`.
 * `<prefix>` is the `dsp` name of its `[[machine]]`, else its id with `-` changed to `_`.
 * The host writes `entries` records of `dk_sample_pool_entry` (<dk/sample/pool.h>) into the state of each voice. The table must be after the first
 * `state_clear_bytes` bytes and inside `state_bytes`, or the build refuses the voice.
 *
 * A voice must read `ready` and `token` of a record again before each read of the sample data, at least one time in each block.
 * When `ready` is 0, or `token` is not the value at the start of the voice, stop the voice without a read. The host uses the memory again without a wait. The peer plays mono.
 */
typedef struct dk_voice_pool {
    uint32_t state_offset; /**< the byte offset of the table in the voice state, a multiple of 4 */
    uint32_t entries;      /**< the number of records, at most the `entries` of the store */
} dk_voice_pool;

/** The sample store of a DSP host, version 1. */
typedef struct dk_sample_store_v1 {
    uint32_t magic;        /**< `DK_SS_MAGIC` */
    uint16_t major, minor; /**< `DK_SS_MAJOR` and `DK_SS_MINOR` */
    uint32_t size;         /**< the size of this table in bytes */
    uint16_t entries;      /**< the number of pool entries of each voice type */
    uint16_t flags;        /**< `DK_SS_STEREO` */
    uint32_t heap_bytes;   /**< the size of the sample heap, shared by all voice types */
    uint32_t chunk_frames; /**< the most frames of one `write` call */
    void *ctx;             /**< the first argument of each call */
    /**
     * Claims memory for a sample and writes its token. The token is not 0 and is new on each call; it is the `token` of the pool record.
     * `channels` is 1 or 2, the layout of the data that you write. An entry in use is hidden at once, and the new sample replaces it.
     * `DK_E_NOMEM`: no free block is large enough, even when the total free space is. `DK_E_FORMAT`: a type without a pool, an index past the pool, or 0 frames or rate.
     */
    int32_t (*reserve)(void *ctx, uint32_t owner, uint32_t index, uint32_t frames, uint32_t rate,
                       uint32_t channels, uint32_t *token_out);
    /**
     * Copies the next frames of 16-bit data, at most `chunk_frames`, interleaved for stereo. Write in order: `frame_offset` is the number of frames written so far.
     * The host copies the data before it returns `DK_OK`, and keeps no pointer. On `DK_SS_LOADING`, call again with the same data.
     */
    int32_t (*write)(void *ctx, uint32_t owner, uint32_t index, uint32_t token,
                     uint32_t frame_offset, const int16_t *pcm, uint32_t frames);
    /** Makes the sample visible to the voices from the next block. `DK_E_FORMAT` when the token is old or not all frames are written. */
    int32_t (*publish)(void *ctx, uint32_t owner, uint32_t index, uint32_t token);
    /** Empties an entry. The voices do not see it from now on, and its memory is free at the end of the frame, also while a voice plays. An empty entry gives `DK_OK`. */
    int32_t (*clear)(void *ctx, uint32_t owner, uint32_t index);
    /** Writes the largest block that `reserve` can get now, in mono frames. It claims nothing. A cleared entry counts after the end of the frame. Since minor 1. */
    int32_t (*free)(void *ctx, uint32_t *frames_out);
    /**
     * Returns a number for the current start of the host, or 0 while it cannot keep samples. When the number changes to another value that is not 0, the pool is empty:
     * call `reserve` again for each sample. Since minor 2.
     */
    uint32_t (*epoch)(void *ctx);
} dk_sample_store_v1;

#endif
