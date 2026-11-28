#include "wt_gen.h"

static uint32_t next(uint32_t *s)
{
    uint32_t x = *s;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    return *s = x;
}

/* One key spectrum: a tilt (1 / h, 1 / h^1.5 or 1 / h^2), a harmonic limit with a faded top quarter, all, odd or even-heavy
   harmonics, two formant bumps and a jitter per harmonic; the fundamental is the strongest harmonic so the pitch stays clear. */
static void key(uint16_t *amp, uint32_t *s)
{
    unsigned tilt = next(s) % 3u, limit = 8u << (next(s) % 6u), parity = next(s) % 3u;
    unsigned c1 = 1 + next(s) % limit, c2 = 1 + next(s) % limit, w1 = 1 + next(s) % 8u,
             w2 = 1 + next(s) % 8u;
    for (unsigned i = 0; i < WT_GEN_HARMONICS; i++) {
        unsigned h = i + 1;
        uint32_t a = 0;
        if (h <= limit) {
            int32_t d1 = (int32_t)h - (int32_t)c1, d2 = (int32_t)h - (int32_t)c2;
            a = tilt == 0   ? 8192u / h
                : tilt == 1 ? 8192u * 16u / wt_isqrt((uint64_t)h * h * h * 256u)
                            : 8192u / (h * h);
            a += a * 4u * w1 * w1 / (w1 * w1 + (uint32_t)(d1 * d1));
            a += a * 2u * w2 * w2 / (w2 * w2 + (uint32_t)(d2 * d2));
            a = a * (128u + next(s) % 128u) / 256u;
            if (h > 1 && ((parity == 1 && !(h & 1u)) || (parity == 2 && (h & 1u))))
                a /= 8u;
            if (h * 4u > limit * 3u)
                a = a * (limit + 1 - h) * 4u / (limit + 4u);
        }
        amp[i] = (uint16_t)(a > 65535u ? 65535u : a);
    }
    if (amp[0] < 8192u)
        amp[0] = 8192u;
}

void wt_gen_begin(wt_gen *g, uint32_t seed, unsigned frames)
{
    uint32_t s = seed * 2654435761u +
                 0x9e3779b9u; /* never 0 for the seeds 0 .. 9999; xorshift needs a non-zero state */
    if (!s)
        s = 1;
    g->frames = frames;
    for (unsigned i = 0; i < WT_GEN_HARMONICS; i++)
        g->phase[i] = (uint16_t)(next(&s) % WAVE_FRAME);
    for (unsigned k = 0; k < WT_GEN_KEYS; k++)
        key(g->amp[k], &s);
}

void wt_gen_frame(const wt_gen *g, wt_work *w, unsigned j)
{
    /* The position in the keys, Q16, and a smoothstep between the two keys around it. */
    uint32_t t = g->frames > 1 ? j * ((WT_GEN_KEYS - 1u) << 16) / (g->frames - 1u) : 0;
    unsigned seg = t >> 16;
    uint32_t f = t & 0xffffu;
    if (seg >= WT_GEN_KEYS - 1u) {
        seg = WT_GEN_KEYS - 2u;
        f = 65536u;
    }
    f = (uint32_t)(((uint64_t)f * f >> 16) * (3u * 65536u - 2u * f) >> 16);
    for (unsigned h = 0; h < WT_HARMONICS; h++)
        w->hre[h] = w->him[h] = 0;
    for (unsigned i = 0; i < WT_GEN_HARMONICS; i++) {
        int32_t a = (int32_t)(((uint64_t)g->amp[seg][i] * (65536u - f) +
                               (uint64_t)g->amp[seg + 1][i] * f) >>
                              16);
        unsigned p = g->phase[i];
        w->hre[i + 1] = (int32_t)(((int64_t)a * w->sn[(p + WAVE_FRAME / 4) % WAVE_FRAME]) >> 22);
        w->him[i + 1] = (int32_t)(((int64_t)a * w->sn[p]) >> 22);
    }
}
