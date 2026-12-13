/* Prints the step mask of a generator of digikit/mantra, as the module computes it: `mask-driver GENERATOR DENSITY VARIANT PASS LENGTH` writes the 128 step bits as a string of 0 and 1 (step 0 first). */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

#include "../src/c/generators/generators.h"

int main(int argc, char **argv)
{
    if (argc != 6)
        return 2;
    const generator *g = generators_find((uint32_t)atoi(argv[1]));
    if (!g)
        return 3;
    const generator_params p = {(uint32_t)atoi(argv[2]), (uint32_t)atoi(argv[3])};
    uint8_t mask[GENERATOR_MASK_BYTES];
    generators_mask(g, &p, (uint32_t)atoi(argv[4]), (uint32_t)atoi(argv[5]), mask);
    for (uint32_t s = 0; s < GENERATOR_MAX_STEPS; ++s)
        putchar((mask[s >> 3] >> (s & 7)) & 1u ? '1' : '0');
    putchar('\n');
    return 0;
}
