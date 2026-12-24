/**
 * @file dk/host/dsp_host.h
 *
 * The DSP host table is the one table that a platform host publishes for the DSP that it offers.
 *
 * Use it in a service that needs voices or a sample store on the DSP. The table is the info table `DK_DSP_HOST_NAME`; in Rust, call `CoreApi::info(name_hash("dsp_host"))`.
 * The table has one part for voices (<dk/host/voice_host.h>) and one for samples (<dk/host/sample_store.h>). A part is NULL when the host does not offer it.
 * Check the magic, the major version and the size of this table. Then check each part that you use; treat a part that fails as absent.
 * When the magic is 0, there is no host yet.
 *
 * Decide what to do from the parts and the device capabilities, never from `kind`.
 */
#ifndef DK_HOST_DSP_HOST_H
#define DK_HOST_DSP_HOST_H
/* For maintainers: core/peer-audio publishes it now, the SHARC host later, as an `[[info]]` table; the Rust mirror is `dkrt_sdk::dsp_host` (runtime/core/sdk) and a host test checks
   that both layouts agree. The publish is atomic: the magic stays 0 until every offered part is initialised and callable (parts initialised at link time may write it in the initialiser).
   New fields go only at the end; `size` says how many bytes the host wrote, and a consumer needs the same major and at least the minor it knows. `effects` is reserved.
   Layout, with P the size of a pointer: magic 0, major 4, minor 6, size 8, kind 12, voices 16, samples 16+P, effects 16+2P, size 16+3P. */

#include <stdint.h>
#include <dk/host/sample_store.h>
#include <dk/host/voice_host.h>

#define DK_DSP_HOST_NAME                                                                           \
    "dsp_host" /**< the name of the info table; its hash is the FNV-1a of these bytes */
#define DK_DH_MAGIC 0x444b4448u /**< 'DKDH' */
#define DK_DH_MAJOR 1
#define DK_DH_MINOR 0

#define DK_DH_KIND_SHARC 1u
#define DK_DH_KIND_PEER 2u

/** The table of a DSP host, version 1. */
typedef struct dk_dsp_host_v1 {
    uint32_t magic;                    /**< `DK_DH_MAGIC`; the host writes it last */
    uint16_t major, minor;             /**< `DK_DH_MAJOR` and `DK_DH_MINOR` */
    uint32_t size;                     /**< the size of this table in bytes */
    uint32_t kind;                     /**< `DK_DH_KIND_*`, for logs only */
    const dk_voice_host_v1 *voices;    /**< the voice table, or NULL */
    const dk_sample_store_v1 *samples; /**< the sample store, or NULL */
    const void *effects;               /**< reserved: NULL */
} dk_dsp_host_v1;

#endif
