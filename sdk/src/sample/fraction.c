#include "fraction.h"

/* The quotient q = value / d and the remainder r = value % d are taken apart: q * n is one product, and r * n / d is built from the bits of n, top first, doubling a quotient and a
   remainder that both stay below d (a doubling that would pass 2^32 is compared as rem >= d - rem) and adding r for each set bit. */
uint32_t __attribute__((noinline)) dk_sample_fraction(uint32_t value, uint32_t n, uint32_t d)
{
    uint32_t q = value / d, r = value % d, hi = 0, rem = 0;
    int bit = 32;
    while (bit > 0 && !((n >> (bit - 1)) & 1u))
        bit--;
    while (bit > 0) {
        uint32_t carry;
        bit--;
        carry = rem >= d - rem;
        rem = carry ? rem - (d - rem) : rem + rem;
        hi = (hi << 1) + carry;
        if ((n >> bit) & 1u) {
            carry = r >= d - rem;
            rem = carry ? r - (d - rem) : rem + r;
            hi += carry;
        }
    }
    return q * n + hi;
}
