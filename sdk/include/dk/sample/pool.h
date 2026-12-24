/**
 * @file dk/sample/pool.h
 *
 * The sample pool holds up to 16 samples of one module, mono or stereo 16-bit, that the voices of a machine play.
 *
 * Use it for a sampler machine. Call `dk_sample_pool_open` in `init` to get the pool handle. Then load a file into an index with `dk_sample_pool_add` or `dk_sample_pool_set`.
 * Call these functions in `init` or in the UI task. The index is also the record number that the DSP reads, so your machine selects a sample with a parameter.
 * The runtime owns the sample memory. A host that plays mono (Syntakt) mixes a stereo file to mono, and `channels` is then 1.
 *
 * The status of an index is `DK_SAMPLE_UNUSED`, `QUEUED`, `LOADING`, `READY`, `UNAVAILABLE`, or a negative `DK_SAMPLE_E_*` error. An error stays until you add the file again or clear the index.
 * `UNAVAILABLE` means that the device has fewer entries than this index. An index that is not `READY` makes no sound.
 *
 * An index never moves: `dk_sample_pool_clear` leaves a hole, so a value in a saved sound or a parameter lock keeps its meaning.
 * `dk_sample_pool_add` uses the first unused index, and `DK_SAMPLE_E_POOL` means that the pool is full. A file that is in the pool already keeps its index.
 * `dk_sample_pool_set` replaces the sample at an index, and returns `DK_SAMPLE_E_CONTRACT` for an index of 16 or more.
 *
 * A path is relative to the sample root, as the file list of <dk/platform/files.h> gives it (for example "KICKS/K1").
 * `dk_sample_pool_path` returns it for each index that is not unused. When the buffer is too small, it returns `DK_SAMPLE_E_SEL_PATH` and does not write.
 *
 * `dk_sample_pool_free` returns the largest free block in mono frames. A stereo sample needs two times its length in one block, so the total free space can be larger.
 * It returns `DK_SAMPLE_E_BUSY` when the answer is not there yet: call it again in a later tick.
 *
 * The pool is not saved. Save your paths in your settings, or use <dk/sample/picker.h>, which does this.
 *
 * Limits: a runtime without sample memory refuses `dk_sample_pool_add` and `dk_sample_pool_set` with `DK_SAMPLE_E_CONTRACT`.
 * On the Digitakt II and Digitone II, at most 2 loaded modules can have a sample pool. A third one does not load.
 */
#ifndef DK_SAMPLE_POOL_H
#define DK_SAMPLE_POOL_H
/* For maintainers: design in docs/design/sample-api-1.5.md. The pool has no project code: the settings overlay and the module reload give each project its own list.
   `dk_sample_pool_add` also accepts a Digitakt II path that starts with '/' (an older form). The word offsets DK_SAMPLE_POOL_W_* and DK_SAMPLE_POOL_ENTRY_WORDS come from sdk.toml [sample]
   (<dk/sample/gen/sample.h>); sdk/dsp/contract/dk_sample_pool.inc has the same numbers. The per-entry control set that the runtime and sdk/dsp/sample/bank.inc share is DK_SAMPLE_POOL_CTL_WORDS words.
   Base addresses of DDR PCM use the NW32 alias (finding 99); PCM format: finding 87. */
#include <dk/core/status.h>
#include <dk/sample/gen/sample.h>
#include <stddef.h>
#include <stdint.h>

/** The states of an entry. */
#define DK_SAMPLE_UNUSED 0
#define DK_SAMPLE_QUEUED 1
#define DK_SAMPLE_LOADING 2
#define DK_SAMPLE_READY 3
#define DK_SAMPLE_UNAVAILABLE 4 /**< the device has fewer entries than this index */
/** The sample errors are the runtime status codes of <dk/core/status.h>. */
#define DK_SAMPLE_E_NOT_FOUND DK_E_NOT_FOUND
#define DK_SAMPLE_E_READ DK_E_READ
#define DK_SAMPLE_E_SHA DK_E_SHA
#define DK_SAMPLE_E_FORMAT DK_E_FORMAT
#define DK_SAMPLE_E_NOMEM DK_E_NOMEM
#define DK_SAMPLE_E_LOADED DK_E_LOADED
#define DK_SAMPLE_E_BUSY DK_E_BUSY
#define DK_SAMPLE_E_TOO_BIG DK_E_TOO_BIG /**< the sample does not fit the live pool */
#define DK_SAMPLE_E_NO_DSP DK_E_NO_DSP
#define DK_SAMPLE_E_DSP_XFER DK_E_DSP_XFER
#define DK_SAMPLE_E_SEL_PATH                                                                       \
    DK_E_SEL_PATH /**< a bad path, or `dk_sample_pool_path`: the buffer is too small */
#define DK_SAMPLE_E_CONTRACT DK_E_CONTRACT

#define DK_SAMPLE_E_LOST DK_E_LOST       /**< the sample memory was reset and the reload failed */
#define DK_SAMPLE_E_POOL DK_E_POOL       /**< the pool is full */
#define DK_SAMPLE_E_CHANGED DK_E_CHANGED /**< the file differs from the selection snapshot */

/**
 * The record of one pool index in the DSP data of your module. The runtime writes it, and your DSP code reads it.
 *
 * A voice must read `ready` and `token` again before each read of the sample data, at least one time in each block.
 * When `ready` is not 1, or `token` is not the value at the start of the voice, stop the voice without a read.
 * The runtime uses the memory of a cleared or replaced sample again at once.
 */
typedef struct dk_sample_pool_entry {
    uint32_t ready;    /**< 1 when the sample can be read, else 0; the runtime writes it last */
    uint32_t token;    /**< the identity of the loaded sample: not 0, and new on each load */
    uint32_t frames;   /**< the length in frames */
    uint32_t rate;     /**< Hz */
    uint32_t channels; /**< 1 or 2 */
    uint32_t fmt;      /**< DK_SAMPLE_POOL_FMT_PCM16 */
    uint32_t
        base_l; /**< the address of the left channel: a DSP normal-word address on a SHARC+ device, a byte address in a peer voice */
    uint32_t
        base_r; /**< the address of the right channel, as `base_l`; equal to `base_l` for a mono sample */
} dk_sample_pool_entry;
_Static_assert(sizeof(dk_sample_pool_entry) == DK_SAMPLE_POOL_ENTRY_WORDS * 4u,
               "dk_sample_pool_entry layout");
_Static_assert(offsetof(dk_sample_pool_entry, ready) == DK_SAMPLE_POOL_W_READY * 4u,
               "dk_sample_pool_entry.ready");
_Static_assert(offsetof(dk_sample_pool_entry, token) == DK_SAMPLE_POOL_W_TOKEN * 4u,
               "dk_sample_pool_entry.token");
_Static_assert(offsetof(dk_sample_pool_entry, frames) == DK_SAMPLE_POOL_W_FRAMES * 4u,
               "dk_sample_pool_entry.frames");
_Static_assert(offsetof(dk_sample_pool_entry, rate) == DK_SAMPLE_POOL_W_RATE * 4u,
               "dk_sample_pool_entry.rate");
_Static_assert(offsetof(dk_sample_pool_entry, channels) == DK_SAMPLE_POOL_W_CHANNELS * 4u,
               "dk_sample_pool_entry.channels");
_Static_assert(offsetof(dk_sample_pool_entry, fmt) == DK_SAMPLE_POOL_W_FMT * 4u,
               "dk_sample_pool_entry.fmt");
_Static_assert(offsetof(dk_sample_pool_entry, base_l) == DK_SAMPLE_POOL_W_BASE_L * 4u,
               "dk_sample_pool_entry.base_l");
_Static_assert(offsetof(dk_sample_pool_entry, base_r) == DK_SAMPLE_POOL_W_BASE_R * 4u,
               "dk_sample_pool_entry.base_r");
#define DK_SAMPLE_POOL_FMT_PCM16 1u /**< 16-bit PCM; the only format */

/** What `dk_sample_pool_info` writes (16 bytes). It works for a `READY` index only. */
typedef struct dk_sample_info {
    uint32_t frames;   /**< the length in frames */
    uint32_t rate;     /**< Hz */
    uint32_t channels; /**< 1 or 2 */
    uint32_t token;    /**< the token of the sample; give it to the peak functions */
} dk_sample_info;
_Static_assert(sizeof(dk_sample_info) == 16, "dk_sample_info layout");

/**
 * One minimum and maximum pair of the sample overview.
 *
 * `dk_sample_pool_peaks` writes up to `DK_SAMPLE_PEAK_BINS` pairs: give it a buffer of 2048 bytes and the token of the sample. It returns the number of pairs.
 * Each pair covers `frames / 512` frames, rounded up, of both channels, and includes zero.
 * It returns an error and does not write when the token is old or the index is not ready. `DK_SAMPLE_E_CHANGED` can also mean that the overview is not ready yet: call again.
 * A ready sample can have no overview.
 *
 * `dk_sample_pool_peaks_window` writes `columns` pairs for the frames `first` to `first + frames - 1`. The runtime computes them in the background.
 * It returns `columns` when the buffer has them, 0 while it works, or a negative error. After 0, call again from your draw function with the same arguments.
 * `columns` is 1 to `DK_SAMPLE_WINDOW_MAX`, the buffer holds `columns * 4` bytes on a 2-byte boundary, and `frames` is at least 1.
 * All modules share one window: a call with other arguments, also from another module, replaces it. The frames must be inside the sample, else `DK_E_RANGE`.
 * Call both functions from the UI task.
 */
typedef struct dk_sample_peak {
    int16_t min; /**< the lowest sample of the bin or column */
    int16_t max; /**< the highest sample of the bin or column */
} dk_sample_peak;

#endif
