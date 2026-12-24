/* <dk/platform/hash32.h>: the file hash of the store and of the Elektron +Drive (a lookup3 variant over big-endian words, seed 0x43fa243a).
 * One implementation in the runtime (the imports dk_hash32_init, dk_hash32_update and dk_hash32_finish); the host's dksample::content_hash gives the same value.
 *
 *   dk_hash32 s;  dk_hash32_init(&s);  dk_hash32_update(&s, p, n);  ...  uint32_t h = dk_hash32_finish(&s);
 *
 * dk_hash32_finish returns `hash | 1`, the value the store keeps: 4 bytes big-endian in the first bytes of a 32-byte table slot (the rest
 * zero), and what dk_files_close writes to its `hash_out`. The state is the caller's, 28 bytes, 4-byte aligned. Feed the bytes in any piece
 * sizes (the tail of 1 to 12 bytes is carried inside the state); a 16-byte aligned multiple of 512 bytes is the fast case. */
#ifndef DK_HASH32_H
#define DK_HASH32_H

#include <dk/core/module.h>

/* The state of runtime/core/src/rs/src/hash32.rs (a, b, c, n, buf). Opaque: use dk_hash32_*. */
typedef struct dk_hash32 {
    uint32_t a;      /**< private: the first hash word */
    uint32_t b;      /**< private: the second hash word */
    uint32_t c;      /**< private: the third hash word */
    uint32_t n;      /**< private: the number of bytes so far */
    uint8_t buf[12]; /**< private: the bytes that the next block takes */
} dk_hash32;
_Static_assert(sizeof(dk_hash32) == 28, "dk_hash32 layout");

/* The 4 bytes of the file hash `h` as the store and `dk_files_close` write them. */
static inline void dk_hash32_bytes(uint32_t h, uint8_t out[4])
{
    out[0] = (uint8_t)(h >> 24);
    out[1] = (uint8_t)(h >> 16);
    out[2] = (uint8_t)(h >> 8);
    out[3] = (uint8_t)h;
}

#endif
