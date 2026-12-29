/* name_hash: see name_hash.h. */
#include "name_hash.h"

uint32_t name_hash_mix(uint32_t h, uint8_t byte)
{
    return (h ^ byte) * 0x01000193u;
}

uint32_t name_hash(const char *name)
{
    uint32_t h = NAME_HASH_START;
    for (; *name; ++name)
        h = name_hash_mix(h, (uint8_t)*name);
    return h;
}
