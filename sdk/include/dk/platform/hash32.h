/**
 * @file dk/platform/hash32.h
 *
 * The file hash is the 32-bit content hash that the digikit store and the Elektron +Drive keep for each file.
 *
 * Use it to check a file against the hash of a listing, or to give `dk_files_create` the hash that you expect. You give the state, 28 bytes on a 4-byte boundary.
 *
 *   dk_hash32 s;  dk_hash32_init(&s);  dk_hash32_update(&s, p, n);  uint32_t h = dk_hash32_finish(&s);
 *
 * Call `dk_hash32_update` with pieces of any size. A multiple of 512 bytes on a 16-byte boundary is the fastest.
 * The result has bit 0 set. It is the value that `dk_files_close` writes to `hash_out`, high byte first. */
#ifndef DK_HASH32_H
#define DK_HASH32_H

/* For maintainers: a lookup3 variant over big-endian words with seed 0x43fa243a, implemented once in the runtime; the host's dksample::content_hash gives the same value.
   The state is runtime/core/src/rs/src/hash32.rs (a, b, c, n, buf). The store keeps the 4 bytes big-endian at the start of a 32-byte table slot, the rest zero. */
#include <dk/core/module.h>

/** The state of a file hash. Do not read or set its members; use the `dk_hash32_*` functions. */
typedef struct dk_hash32 {
    uint32_t a;      /**< private */
    uint32_t b;      /**< private */
    uint32_t c;      /**< private */
    uint32_t n;      /**< private */
    uint8_t buf[12]; /**< private */
} dk_hash32;
_Static_assert(sizeof(dk_hash32) == 28, "dk_hash32 layout");

/** Writes the hash `h` as 4 bytes, high byte first, as `dk_files_close` writes it.
    @param h the hash from `dk_hash32_finish`
    @param out receives the 4 bytes */
static inline void dk_hash32_bytes(uint32_t h, uint8_t out[4])
{
    out[0] = (uint8_t)(h >> 24);
    out[1] = (uint8_t)(h >> 16);
    out[2] = (uint8_t)(h >> 8);
    out[3] = (uint8_t)h;
}

#endif
