/* core/dsp-memory-port, ColdFire: the table `memory_port_info`. It tells the card that this image has the flashed road into the DSP's
 * memory, what that road can do and where the memory lies. The card reads it in services/sound-memory/src/port_info.rs, which has the
 * word list. The table states its own bytes: a later core adds words at its end only.
 *
 * The range is [adapter.sample_pool] ddr_base and ddr_bytes of the device file (build/gen/dsp-memory-{dev}.h, `patchkit gen`). */
#include <stdint.h>

#include "../../../../../sdk/dsp/contract/dk_memory_port.inc"
#include "dsp-memory-dn2.h"

const struct {
    uint32_t magic, table_bytes, version, block_bytes, buffer_bytes, buffers, base, bytes;
} memory_port_info = {
    0x444b4d50, /* "DKMP" */
    32,
    DK_MEMORY_VERSION_NUMBER,
    DK_MEMORY_BLOCK_BYTES,
    DK_MEMORY_BUFFER_ROOM,
    DK_MEMORY_BUFFER_COUNT,
    DSP_MEMORY_BASE,
    DSP_MEMORY_BYTES,
};
