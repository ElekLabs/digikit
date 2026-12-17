/* track_value: the bytes stored for one track of digikit/mantra, as a codec over memory (no SDK call). One
 * value, at most TRACK_VALUE_MAX bytes:
 *
 *     version 1 | flags 1 | chosen generator 4 | group...          the integers are big-endian
 *     group   = generator 4 | count 1 | parameter...
 *     parameter = name 4 | value (a zigzag varint of 1 to 5 bytes)
 *
 * Flags bit 0 is on or off. A generator and a parameter are the FNV-1a hashes of their names (`name_hash`),
 * never their places.
 *
 * A group holds the values the user wrote for one generator, every one of them, equal to the default or not,
 * so a saved project does not change when a default does. A parameter never written has no entry and reads
 * as the default. Switching a track's generator and back keeps what the user set. The groups are in the
 * order the generators were chosen, the chosen one first.
 *
 * A value that is missing, shorter than the header, of another version or not well formed is no value (the
 * track reads as off). Groups and parameters this build does not know are carried over unchanged whenever
 * the value is built again, as far as they fit. */
#ifndef TRACK_VALUE_H
#define TRACK_VALUE_H
#include <stdint.h>

#include "generator.h"

#define TRACK_VALUE_VERSION 1u
/* The most bytes of a value: what the module writes and the most it reads. A longer value loses the groups of
 * the generators chosen longest ago (the last ones); the chosen generator's group (at most 5 + 4 * 9 bytes)
 * always stays. */
#define TRACK_VALUE_MAX 128u

/* 1 when v[0..len) is a whole value of this version. */
int track_value_valid(const uint8_t *v, uint32_t len);

/* The flag `on` and the hash of the chosen generator of a valid value. */
uint32_t track_value_on(const uint8_t *v);
uint32_t track_value_generator(const uint8_t *v);

/* The value stored for the parameter with the hash `param` in the first group of `generator`: 1 and the
 * value in `out`, or 0 when it holds none (it reads as the default). */
int track_value_param(const uint8_t *v, uint32_t len, uint32_t generator, uint32_t param,
                      int32_t *out);

/* `v` (len bytes) with the on flag set to `on`, in `out`: its length, or 0 when `v` is not valid. Everything else is as it was. */
uint32_t track_value_with_on(const uint8_t *v, uint32_t len, uint32_t on,
                             uint8_t out[TRACK_VALUE_MAX]);

/* Builds the value of a track in `out` and returns its length: `on`, the generator `g` chosen, and its
 * `values` (in the order it declares them, held to their range by the caller) for the parameters whose bit
 * is set in `stored` (bit i for parameter i).
 *
 * What `old` (len bytes; none with len 0 or an invalid value) holds besides is kept as far as it fits: first
 * the parameters of g's group that g does not declare, then the other groups in their order. The group of g
 * is first, so it never is the part that does not fit; the groups that do not fit are the last ones. */
uint32_t track_value_build(const uint8_t *old, uint32_t len, uint32_t on,
                           const dk_generator_info *g, const int32_t *values, uint32_t stored,
                           uint8_t out[TRACK_VALUE_MAX]);

#endif
