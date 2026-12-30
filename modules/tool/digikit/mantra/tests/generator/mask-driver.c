/* Prints the steps of a mantra generator: `mask-driver NAME DENSITY VARIANT PASS LENGTH`.
 * The output is 128 characters 0 and 1, step 0 first. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

#include "generator/generators.h"

int main(int argc, char **argv)
{
    if (argc != 6)
        return 2;
    const dk_generator_info *g = generators_find_name(argv[1]);
    if (!g)
        return 3;
    const int32_t values[4] = {atoi(argv[2]), atoi(argv[3]), 0, 0};
    uint8_t mask[GENERATOR_MASK_BYTES];
    generators_make_steps(g, values, (uint32_t)atoi(argv[4]), (uint32_t)atoi(argv[5]), 0, mask);
    for (uint32_t s = 0; s < GENERATOR_MAX_STEPS; ++s)
        putchar((mask[s >> 3] >> (s & 7)) & 1u ? '1' : '0');
    putchar('\n');
    return 0;
}
