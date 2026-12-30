/* track_value: the format of the stored bytes of one track. Integers are big-endian.
 *     version 1 | flags 1 (bit 0: on) | chosen generator 4 | group...
 *     group = generator 4 | count 1 | (name 4 | value: zigzag varint)... */
#ifndef TRACK_VALUE_H
#define TRACK_VALUE_H
#include <stdint.h>

#include "generator.h"

/* Names are stored as `name_hash`. The groups are in the order of selection, the current one first.
 * A group has each value the user wrote, also a default, so a new default changes no project.
 * A value that is short, malformed or of another version reads as off. */
#define TRACK_VALUE_VERSION 1u
/* A longer value loses the groups selected longest ago. 16 tracks use at most 2384 bytes of
 * the 8 KiB settings record. */
#define TRACK_VALUE_MAX 128u

int track_value_valid(const uint8_t *v, uint32_t len);

/* Of a valid value. */
uint32_t track_value_on(const uint8_t *v);
uint32_t track_value_generator(const uint8_t *v);

/* 1 and the value of `param` in the first group of `generator`, or 0 when not stored. */
int track_value_param(const uint8_t *v, uint32_t len, uint32_t generator, uint32_t param,
                      int32_t *out);

/* Returns the length, or 0 when `v` is not valid. */
uint32_t track_value_with_on(const uint8_t *v, uint32_t len, uint32_t on,
                             uint8_t out[TRACK_VALUE_MAX]);

/* Returns the length. Bit i of `stored` selects `values[i]`, in range.
 * Other data of `old` stays when it fits: unknown params of `g`, then the other groups. */
uint32_t track_value_build(const uint8_t *old, uint32_t len, uint32_t on,
                           const dk_generator_info *g, const int32_t *values, uint32_t stored,
                           uint8_t out[TRACK_VALUE_MAX]);

#endif
