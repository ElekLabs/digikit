#include "wt.h"

/* sin and cos of 2 pi / 2048, Q30. */
#define SIN1 3294193
#define COS1 1073736771

static int32_t mul30(int32_t a, int32_t b)
{
    return (int32_t)(((int64_t)a * b + (1 << 29)) >> 30);
}

void wt_init(wt_work *w)
{
    /* A quarter wave by rotation, mirrored: the error stays below 2^-20. */
    int32_t s = 0, c = 1 << 30;
    for (unsigned k = 0; k <= WAVE_FRAME / 4; k++) {
        int32_t v = k == WAVE_FRAME / 4 ? 1 << 30 : s;
        w->sn[k] = v;
        w->sn[WAVE_FRAME / 2 - k] = v;
        w->sn[(WAVE_FRAME / 2 + k) % WAVE_FRAME] = -v;
        w->sn[(WAVE_FRAME - k) % WAVE_FRAME] = -v;
        int32_t s2 = mul30(s, COS1) + mul30(c, SIN1);
        c = mul30(c, COS1) - mul30(s, SIN1);
        s = s2;
    }
    w->sn[0] = w->sn[WAVE_FRAME / 2] = 0;
}

uint32_t wt_level_size(unsigned k)
{
    return k < 5 ? WAVE_FRAME : 32768u >> k;
}

uint32_t wt_level_cum(unsigned k)
{
    return k < 5 ? WAVE_FRAME * k : 12288u - (65536u >> k);
}

unsigned wt_shape(uint32_t frames, int *mips)
{
    unsigned n = frames / WAVE_MIP_FRAME;
    *mips = n >= 1 && n <= WAVE_MAX_FRAMES && n * WAVE_MIP_FRAME == frames;
    if (*mips)
        return n;
    n = frames / WAVE_FRAME;
    return n > WAVE_MAX_FRAMES ? WAVE_MAX_FRAMES : n;
}

uint32_t wt_isqrt(uint64_t v)
{
    uint64_t r = 0, bit = (uint64_t)1 << 62;
    while (bit > v)
        bit >>= 2;
    for (; bit; bit >>= 2) {
        if (v >= r + bit) {
            v -= r + bit;
            r = (r >> 1) + bit;
        } else
            r >>= 1;
    }
    return (uint32_t)r;
}

void wt_fft(wt_work *w, unsigned log2n, int forward)
{
    unsigned n = 1u << log2n;
    int32_t *re = w->re, *im = w->im;
    for (unsigned i = 1, j = 0; i < n; i++) {
        unsigned bit = n >> 1;
        for (; j & bit; bit >>= 1)
            j ^= bit;
        j ^= bit;
        if (i < j) {
            int32_t t = re[i];
            re[i] = re[j];
            re[j] = t;
            t = im[i];
            im[i] = im[j];
            im[j] = t;
        }
    }
    for (unsigned len = 2; len <= n; len <<= 1) {
        unsigned half = len >> 1, stride = WAVE_FRAME / len;
        for (unsigned k = 0; k < half; k++) {
            int32_t wr = w->sn[(k * stride + WAVE_FRAME / 4) % WAVE_FRAME];
            int32_t wi = forward ? -w->sn[k * stride] : w->sn[k * stride];
            for (unsigned i = k; i < n; i += len) {
                unsigned j = i + half;
                int32_t tr = mul30(re[j], wr) - mul30(im[j], wi);
                int32_t ti = mul30(re[j], wi) + mul30(im[j], wr);
                re[j] = re[i] - tr;
                im[j] = im[i] - ti;
                re[i] += tr;
                im[i] += ti;
            }
        }
    }
}

void wt_analyse(wt_work *w, const int16_t *frame)
{
    for (unsigned i = 0; i < WAVE_FRAME; i++) {
        w->re[i] = frame[i];
        w->im[i] = 0;
    }
    wt_fft(w, 11, 1);
    for (unsigned h = 1; h < WT_HARMONICS; h++) { /* X / 2048 * 256, rounded once */
        w->hre[h] = (w->re[h] + 4) >> 3;
        w->him[h] = (w->im[h] + 4) >> 3;
    }
    w->hre[0] = w->him[0] = 0;
}

uint32_t wt_synth(wt_work *w, unsigned k)
{
    unsigned size = wt_level_size(k), log2n = 0, top = WT_HARMONICS >> k;
    uint32_t peak = 0;
    while ((1u << log2n) < size)
        log2n++;
    if (top > size / 2 - 1)
        top = size / 2 - 1;
    for (unsigned i = 0; i < size; i++)
        w->re[i] = w->im[i] = 0;
    for (unsigned h = 1; h <= top; h++) {
        w->re[h] = w->re[size - h] = w->hre[h];
        w->im[h] = w->him[h];
        w->im[size - h] = -w->him[h];
    }
    wt_fft(w, log2n, 0);
    for (unsigned i = 0; i < size; i++) {
        uint32_t a = (uint32_t)(w->re[i] < 0 ? -w->re[i] : w->re[i]);
        if (a > peak)
            peak = a;
    }
    return peak;
}

void wt_store(wt_work *w, int16_t *table, unsigned n, unsigned j, uint32_t gain_q16)
{
    for (unsigned k = 0; k < WAVE_LEVELS; k++) {
        unsigned size = wt_level_size(k);
        int16_t *out = table + n * wt_level_cum(k) + j * size;
        uint32_t peak = wt_synth(w, k);
        /* level 0 comes first and sets the frame's gain; a frame below half a step of int16 is silence, not noise (and the gain fits) */
        if (!gain_q16)
            gain_q16 = peak >= 128 ? (uint32_t)(((uint64_t)WT_PEAK << 24) / peak) : 65536;
        for (unsigned i = 0; i < size; i++) {
            int64_t v = ((int64_t)w->re[i] * gain_q16 + ((int64_t)1 << 23)) >> 24;
            out[i] = (int16_t)(v > 32767 ? 32767 : v < -32768 ? -32768 : v);
        }
    }
}
