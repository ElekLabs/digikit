/**
 * @file dk/host/voice_host.h
 *
 * The voice host is the table of a platform host that plays a digikit machine voice on a track.
 *
 * Use it in a service that installs machine voices; a module does not call it. It is the `voices` part of the DSP host table (<dk/host/dsp_host.h>). A device has one host.
 * Install a voice type with `install`, bind tracks with `bind`, and remove the type with `retire`.
 *
 * Rules for all calls:
 * - Call them in the UI task. They do not block.
 * - A call returns `DK_OK`, `DK_VH_LOADING`, or a negative `DK_E_*` code. On `DK_VH_LOADING`, call again as the function says.
 * - The host keeps no pointer to your memory and no callback after a call returns. So a service can reload, `retire` its types and install them again.
 * - The host reads the knob values of each track itself: no control value goes through this table.
 * - The payload format belongs to the host kind. The build writes it; do not read it. The host reads the voice description (voices, state size, parameter count) from it.
 */
#ifndef DK_HOST_VOICE_HOST_H
#define DK_HOST_VOICE_HOST_H
/* For maintainers: core/peer-audio offers this table now, core/dsp-voice later; it is no `[[info]]` table of its own. The machines service finds it through `dsp_host`. The Rust
   mirror is `dkrt_sdk::voice_host` (runtime/core/sdk), and a host test checks that both layouts agree. New fields go only at the end of dk_voice_host_v1; `size` says how many bytes the host
   wrote, and a consumer needs the same major and at least the minor it knows. patchkit writes the payload from the module's `requires`.
   Layout, with P the size of a pointer. dk_voice_install: payload 0, payload_bytes P, range_min align(P+4,4), range_max range_min+32, cost range_max+32, owner cost+4, size align(owner+4,P).
   dk_voice_stats: six u32, 24 bytes. dk_voice_host_v1: magic 0, major 4, minor 6, size 8, tracks 12, types_max 14, payload_bytes_max 16, state_bytes_max 20, budget 24, flags 28, ctx 32,
   install 32+P, bind 32+2P, retire 32+3P, stats 32+4P, size 32+5P. */

#include <stdint.h>
#include <dk/core/status.h>

#define DK_VOICE_HOST_NAME                                                                         \
    "voice_host" /**< the name of the info table; its hash is the FNV-1a of these bytes */
#define DK_VH_MAGIC 0x444b5648u /**< 'DKVH' */
#define DK_VH_MAJOR 1
#define DK_VH_MINOR 0
#define DK_VH_LOADING 1 /**< the status of a call that is not finished */
#define DK_VH_RANGES 8  /**< range entries of an install: DK_MAX_PARAMS */

#define DK_VH_STEREO 0x1u /**< the host can play a stereo voice */

/** The request of one `install` call. */
typedef struct dk_voice_install {
    const void *
        payload; /**< the voice code as the build packed it for this host; NULL with `payload_bytes` 0 installs the silent voice */
    uint32_t payload_bytes; /**< the size of `payload` in bytes */
    int32_t range_min
        [DK_VH_RANGES]; /**< the lowest value of each parameter as a knob word (the value times 256), 0 to 0xffff; the host limits values to it */
    int32_t range_max[DK_VH_RANGES]; /**< the highest values, as `range_min` */
    uint32_t cost; /**< the cost of one voice for each block (`dsp_cost_voice` of the module) */
    uint32_t
        owner; /**< the id of the module that installs the type, valid while it is installed; one id owns one type. 0 for a silent or placeholder type of the service. */
} dk_voice_install;

/** The load counters of one voice type, in ticks of the host timer. This table has no call that turns the counters on, so only `faults` counts. */
typedef struct dk_voice_stats {
    uint32_t calls;     /**< the number of note_on and render calls */
    uint32_t sum;       /**< the time of all calls */
    uint32_t max_call;  /**< the time of the longest call */
    uint32_t max_block; /**< the most time that one block spent on the type */
    uint32_t overruns;  /**< the blocks above the host's time limit */
    uint32_t faults;    /**< the number of voice faults */
} dk_voice_stats;

/** The voice table of a DSP host, version 1. */
typedef struct dk_voice_host_v1 {
    uint32_t magic;             /**< `DK_VH_MAGIC` */
    uint16_t major, minor;      /**< `DK_VH_MAJOR` and `DK_VH_MINOR` */
    uint32_t size;              /**< the size of this table in bytes */
    uint16_t tracks;            /**< the number of tracks that can play a voice */
    uint16_t types_max;         /**< the most voice types at one time */
    uint32_t payload_bytes_max; /**< the largest payload in bytes */
    uint32_t
        state_bytes_max; /**< the largest state of one voice type in bytes: `state_bytes` times its voices */
    uint32_t
        budget; /**< the largest cost of one voice type in each block: `cost` times its voices */
    uint32_t flags; /**< `DK_VH_STEREO` */
    void *ctx;      /**< the first argument of each call */
    /**
     * Installs a voice type. On entry, `*type_out` is the machine type that you want (the host uses it or refuses), or 0 to let the host choose.
     * A host that reads the machine type of each track itself (the peer) refuses 0 with `DK_E_TYPE_RANGE`.
     * The host copies the payload in the call that accepts the request. It refuses a bad payload or range with `DK_E_FORMAT`.
     * It refuses with `DK_E_TYPE_USED` a payload for a type that has code, and an `owner` that has another type. It refuses with `DK_E_NOMEM` when `cost` times the voices does not fit `budget`, or when a limit of this table is passed.
     * On `DK_VH_LOADING` with `*type_out` not 0, the request is accepted: call again with that type and a NULL payload.
     * With `*type_out` 0, the host did not accept the request: it is busy or not ready. Send your full request again later. The host has one install at a time; it ends with `DK_OK`, an error, or `retire` of its type.
     * A NULL payload of 0 bytes installs a silent voice. It reserves the type, or stops the code of an installed type and keeps the number. A later payload takes the type over.
     */
    int32_t (*install)(void *ctx, const dk_voice_install *req, uint32_t *type_out);
    /** Tells the host that the machine of a track changed. Type 0 is the stock machine. Call it on each change; some hosts only check the arguments. Returns `DK_E_NOT_FOUND` for a type that is not installed, and `DK_E_FORMAT` for a track that the type cannot play. */
    int32_t (*bind)(void *ctx, uint32_t track, uint32_t type);
    /** Removes a type; call again while it returns `DK_VH_LOADING`. Meanwhile its tracks play silence. The host frees the code and state only when it returns `DK_OK`. */
    int32_t (*retire)(void *ctx, uint32_t type);
    /** Writes the load counters of a type. It can return `DK_VH_LOADING` while the DSP sends them: call again, never from an interrupt. */
    int32_t (*stats)(void *ctx, uint32_t type, dk_voice_stats *out);
} dk_voice_host_v1;

#endif
