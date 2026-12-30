/* name_hash: the 32-bit FNV-1a hash, the one owner of its constants. `name_hash` is how the SDK hashes names
 * (a service export, an info table); mantra stores generators and their parameters by it, never by position.
 * The same hash, built up byte by byte, is the revision of the track settings. */
#ifndef NAME_HASH_H
#define NAME_HASH_H
#include <stdint.h>

/* The hash of no bytes: where a hash that is built up byte by byte starts. */
#define NAME_HASH_START 0x811c9dc5u

/* The hash `h` after one more `byte`. */
uint32_t name_hash_mix(uint32_t h, uint8_t byte);

/* The hash of the NUL-terminated `name`. */
uint32_t name_hash(const char *name);

#endif
