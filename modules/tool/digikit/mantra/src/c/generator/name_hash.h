/* name_hash: the 32-bit FNV-1a hash, as the SDK hashes names. */
#ifndef NAME_HASH_H
#define NAME_HASH_H
#include <stdint.h>

/* The hash of no bytes. */
#define NAME_HASH_START 0x811c9dc5u

uint32_t name_hash_mix(uint32_t h, uint8_t byte);
/* Mixes the 4 bytes of `word`, the low one first. */
uint32_t name_hash_mix_word(uint32_t h, uint32_t word);

uint32_t name_hash(const char *name);

#endif
