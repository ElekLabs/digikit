/**
 * @file dk/fixed/q31.h
 *
 * Q31 fixed-point arithmetic for audio code on a ColdFire.
 *
 * On a ColdFire with a multiply-accumulate unit (EMAC) the product is one instruction of that unit. On every other target the same numbers come from C, so a test on the
 * host runs the same code. Call `dk_q31_begin` before the first product and `dk_q31_end` after the last one.
 */
#ifndef DK_FIXED_Q31_H
#define DK_FIXED_Q31_H
/* For maintainers: tests/peer_q31 of packages/patchkit runs the EMAC verbs and the C ones on the emulated ColdFire over the same values. */
#include <dk/machines/gen/machine.h> /* DK_BLOCK */
#include <stdint.h>

#if defined(__mcfemac__) ||                                                                        \
    defined(__mcfv4__) /* gcc names the EMAC of a MCF5441x by its core only */
#define DK_Q31_EMAC 1
#endif

/** The mode of the arithmetic unit that `dk_q31_begin` found. */
typedef uint32_t dk_q31_mode;

/** The high 32 bits of the unsigned 64-bit product, in C: no 64-bit type and no library call. */
static inline __attribute__((always_inline)) uint32_t dk_q31_mulhi_u32(uint32_t a, uint32_t b)
{
    uint32_t ah = a >> 16, al = a & 0xffff, bh = b >> 16, bl = b & 0xffff;
    uint32_t ll = al * bl, lh = al * bh, hl = ah * bl, hh = ah * bh;
    uint32_t mid = (ll >> 16) + (lh & 0xffff) + (hl & 0xffff);
    return hh + (lh >> 16) + (hl >> 16) + (mid >> 16);
}

/** The C form of `dk_q31_mul`: the same result on every target. */
static inline __attribute__((always_inline)) int32_t dk_q31_mul_c(int32_t a, int32_t b)
{
    uint32_t ua = (uint32_t)a, ub = (uint32_t)b;
    uint32_t high = dk_q31_mulhi_u32(ua, ub) - (a < 0 ? ub : 0) - (b < 0 ? ua : 0); /* signed */
    return (int32_t)((high << 1) | ((ua * ub) >> 31));
}

/**
 * Sets the unit to signed fractions, no rounding and no saturation, and empties accumulator 0.
 * @return the mode to give back to `dk_q31_end`
 */
static inline __attribute__((always_inline)) dk_q31_mode dk_q31_begin(void)
{
    dk_q31_mode mode = 0;
#ifdef DK_Q31_EMAC
    uint32_t drained;
    __asm__ volatile("move.l %%macsr,%0\n\t"
                     "move.l #0x20,%%macsr\n\t"
                     "movclr.l %%acc0,%1"
                     : "=d"(mode), "=d"(drained));
#endif
    return mode;
}

/**
 * Restores the mode. Accumulator 0 is empty after every `dk_q31_mul`, so the code that runs next finds it empty.
 * @param mode the value of `dk_q31_begin`
 */
static inline __attribute__((always_inline)) void dk_q31_end(dk_q31_mode mode)
{
#ifdef DK_Q31_EMAC
    __asm__ volatile("move.l %0,%%macsr" : : "d"(mode));
#else
    (void)mode;
#endif
}

/**
 * The product of two Q31 numbers: `a * b / 2^31`, rounded down. -1 times -1 gives -1 (`INT32_MIN`): there is no saturation.
 * @param a a Q31 number
 * @param b a Q31 number
 * @return the Q31 product
 */
static inline __attribute__((always_inline)) int32_t dk_q31_mul(int32_t a, int32_t b)
{
#ifdef DK_Q31_EMAC
    int32_t product;
    __asm__ volatile("mac.l %1,%2,%%acc0\n\t"
                     "movclr.l %%acc0,%0"
                     : "=d"(product)
                     : "d"(a), "d"(b));
    return product;
#else
    return dk_q31_mul_c(a, b);
#endif
}

/**
 * The float32 bits of `sign * magnitude / 2^31`, rounded half up. No FPU is necessary.
 * @param magnitude 0 to 2^31 - 1
 * @param negative 1 for a negative value, else 0
 * @return the bits of the float; +0.0 when `magnitude` is 0
 */
static inline __attribute__((always_inline)) uint32_t dk_q31_float_bits(uint32_t magnitude,
                                                                        uint32_t negative)
{
    if (!magnitude)
        return 0;
    uint32_t shift = (uint32_t)__builtin_clz(magnitude);
    /* 24 bits of mantissa with its leading 1; the leading 1 and a carry of the rounding both add to the exponent */
    uint32_t mantissa = (((magnitude << shift) >> 7) + 1) >> 1;
    return (negative << 31) + ((126 - shift) << 23) + mantissa;
}

/** The C form of `dk_q31_gain_to_floats`: the same result on every target. */
static inline __attribute__((always_inline)) void
dk_q31_gain_to_floats_c(uint32_t *out, const int32_t *in, uint32_t gain, uint32_t step)
{
    for (uint32_t i = 0; i < DK_BLOCK; ++i) {
        uint32_t negative = in[i] < 0;
        uint32_t magnitude = negative ? 0u - (uint32_t)in[i] : (uint32_t)in[i];
        int32_t p = dk_q31_mul_c((int32_t)magnitude, (int32_t)(gain - i * step));
        out[i] = dk_q31_float_bits((uint32_t)(p < 0 ? -p : p) >> 1, negative);
    }
}

/**
 * Writes `DK_BLOCK` Q31 values as float32, each scaled by a gain that falls in equal steps.
 *
 * Value `i` is `sign(in[i]) * floor(|in[i]| * (gain - i * step) / 2^32) / 2^31`, as `dk_q31_float_bits` rounds it. It needs no `dk_q31_begin`: it sets the mode of the
 * unit and restores it.
 * @param out the float32 bits of the block
 * @param in the Q31 values
 * @param gain the gain of the first value, times 2^32; below 2^31
 * @param step the fall of the gain for each value, times 2^32; `31 * step` must be at most `gain`
 */
static inline __attribute__((always_inline)) void
dk_q31_gain_to_floats(uint32_t *out, const int32_t *in, uint32_t gain, uint32_t step)
{
#ifdef DK_Q31_EMAC
    dk_q31_mode saved = dk_q31_begin();
    const int32_t *end = in + DK_BLOCK;
    uint32_t x, sign, shift;
    /* 4: a negative value. -2^31 stays negative after neg.l (5): it is -1 in Q31, and -1 times the gain has the magnitude `gain`. A zero magnitude is +0.0 (3). */
    __asm__ volatile("1:\n\t"
                     "moveq #0,%[sign]\n\t"
                     "move.l (%[in])+,%[x]\n\t"
                     "tst.l %[x]\n\t"
                     "bmi.s 4f\n"
                     "2:\n\t"
                     "mac.l %[x],%[gain],%%acc0\n\t"
                     "movclr.l %%acc0,%[x]\n"
                     "6:\n\t"
                     "lsr.l #1,%[x]\n\t"
                     "beq.s 3f\n\t"
                     "move.l %[x],%[shift]\n\t"
                     "ff1.l %[shift]\n\t"
                     "lsl.l %[shift],%[x]\n\t"
                     "lsr.l #7,%[x]\n\t"
                     "addq.l #1,%[x]\n\t"
                     "lsr.l #1,%[x]\n\t" /* 24 bits with the leading 1, rounded half up */
                     "add.l %[one],%[sign]\n\t"
                     "add.l %[sign],%[x]\n\t"
                     "swap %[shift]\n\t"
                     "lsl.l #7,%[shift]\n\t"
                     "sub.l %[shift],%[x]\n" /* exponent 126 - shift */
                     "3:\n\t"
                     "move.l %[x],(%[out])+\n\t"
                     "sub.l %[step],%[gain]\n\t"
                     "cmpa.l %[end],%[in]\n\t"
                     "bne.s 1b\n\t"
                     "bra.s 7f\n"
                     "4:\n\t"
                     "move.l #0x80000000,%[sign]\n\t"
                     "neg.l %[x]\n\t"
                     "bpl.s 2b\n\t"
                     "move.l %[gain],%[x]\n\t"
                     "bra.s 6b\n"
                     "7:"
                     : [out] "+a"(out), [in] "+a"(in), [gain] "+d"(gain), [x] "=&d"(x),
                       [sign] "=&d"(sign), [shift] "=&d"(shift)
                     : [step] "d"(step), [end] "a"(end), [one] "d"(126u << 23)
                     : "memory", "cc");
    dk_q31_end(saved);
#else
    dk_q31_gain_to_floats_c(out, in, gain, step);
#endif
}
#endif
