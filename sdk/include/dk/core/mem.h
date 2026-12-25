/**
 * @file dk/core/mem.h
 *
 * The memory functions give your module memory from two places: the module arena and the heap of the firmware.
 *
 * `dk_alloc(size)` returns a block from the module arena on a 16-byte boundary, or NULL when the arena is full. The block is not set to zero. Free it with `dk_free`.
 * The arena has 512 KiB for all modules and the runtime, and it also holds the static data of each module. Ask for your blocks in `init` and keep them: do not allocate in `tick`.
 *
 * `dk_fw_alloc(size)` returns a block from the 32 MiB heap of the firmware, or NULL. Use it for a large buffer, for example a transfer buffer. Free it with `dk_fw_free`, never `dk_free`.
 * Samples and projects use this memory too, so free the block when the work is done.
 *
 * `dk_fw_block_read(sector, bytes, buf)` reads sectors of the card with the firmware, and returns 0 on success. `bytes` is a multiple of 512, `buf` is on a 16-byte boundary, and any sector is allowed.
 */
#ifndef DK_MEM_H
#define DK_MEM_H
#include <dk/core/module.h>
#endif
