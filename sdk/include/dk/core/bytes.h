/**
 * @file dk/core/bytes.h
 *
 * The byte functions store and load a 32-bit number with the most significant byte first.
 *
 * Use them for the fields of a protocol or a file. You give a pointer to 4 bytes; no alignment is needed.
 */
#ifndef DK_BYTES_H
#define DK_BYTES_H
#include <stdint.h>

/** Stores `v` in the 4 bytes at `p`, most significant byte first. */
static inline void dk_bytes_put32(uint8_t *p, uint32_t v)
{
    p[0] = (uint8_t)(v >> 24);
    p[1] = (uint8_t)(v >> 16);
    p[2] = (uint8_t)(v >> 8);
    p[3] = (uint8_t)v;
}

/** Returns the number in the 4 bytes at `p`, most significant byte first. */
static inline uint32_t dk_bytes_get32(const uint8_t *p)
{
    return ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16) | ((uint32_t)p[2] << 8) | p[3];
}
#endif
