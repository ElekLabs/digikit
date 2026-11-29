#include "wt_conv.h"

unsigned wt_conv_begin(wt_conv *c, unsigned mode, unsigned want, uint32_t first, uint32_t length)
{
    unsigned whole = length / WAVE_FRAME;
    c->mode = mode;
    c->first = first;
    c->length = length;
    c->period_q8 = 0;
    c->stage = 0;
    c->coarse = 0;
    if (want > WAVE_MAX_FRAMES)
        want = WAVE_MAX_FRAMES;
    c->frames = mode == WT_CONV_FRAMES && whole < want ? whole : want;
    if (!whole)
        c->frames = 0;
    return c->frames;
}

/* Where frame j's place starts: spread evenly over the part, `size` samples before its end at the latest; FRAMES takes whole frames of
   the file. */
static uint32_t place_of(const wt_conv *c, unsigned j, uint32_t size)
{
    uint32_t room = c->length > size ? c->length - size : 0;
    if (c->frames < 2)
        return c->first;
    if (c->mode == WT_CONV_FRAMES)
        return c->first +
               (uint32_t)((uint64_t)(c->length / WAVE_FRAME - 1u) * j / (c->frames - 1u)) *
                   WAVE_FRAME;
    return c->first + (uint32_t)((uint64_t)room * j / (c->frames - 1u));
}

void wt_conv_request(wt_conv *c, unsigned j, uint32_t *first, uint32_t *count, uint32_t *step)
{
    *step = 1;
    *count = WAVE_FRAME;
    if (c->mode != WT_CONV_PITCH) {
        c->stage = 0;
        c->place = place_of(c, j, WAVE_FRAME);
    } else if (c->stage == 0) { /* 4096 samples, every fourth */
        c->place = place_of(c, j, 4096);
        *count = 1024;
        *step = 4;
    } else /* two periods and the room of the fine search and the interpolation */
        *count = 2u * c->coarse + 16u;
    *first = c->place;
}

/* sum of a[i] * b[i] over n points (1024 at most) on values scaled down to 10 bits by `shift`: fits 32 bits. */
static int32_t dot(const int16_t *a, const int16_t *b, unsigned n, unsigned shift)
{
    int32_t sum = 0;
    for (unsigned i = 0; i < n; i++)
        sum += (a[i] >> shift) * (b[i] >> shift);
    return sum;
}

/* The match of n values with the n values `lag` on, 0 .. 4096 (1.0): 2 r / (e0 + e1). */
static int32_t match(const int16_t *x, unsigned lag, unsigned n, unsigned shift)
{
    int32_t r = dot(x, x + lag, n, shift);
    int32_t e = dot(x, x, n, shift) / 2 + dot(x + lag, x + lag, n, shift) / 2;
    return e > 0 && r > 0 ? (int32_t)(((int64_t)r << 12) / e) : 0;
}

/* The shift that brings the largest of n values down to 10 bits. */
static unsigned scale_of(const int16_t *x, unsigned n)
{
    int32_t peak = 0;
    unsigned shift = 0;
    for (unsigned i = 0; i < n; i++) {
        int32_t a = x[i] < 0 ? -x[i] : x[i];
        if (a > peak)
            peak = a;
    }
    while ((peak >> shift) > 1023)
        shift++;
    return shift;
}

uint32_t wt_conv_coarse_period(const int16_t *x)
{
    enum { FIRST = WT_CONV_PERIOD_MIN / 4, LAGS = WT_CONV_PERIOD_MAX / 4 - FIRST + 1 };
    int16_t score[LAGS];
    int32_t best = 0;
    unsigned shift = scale_of(x, 1024);
    /* Lags of 32 .. 1024 samples (8 .. 256 values), matched over 2048 samples. The first local maximum within 5 % of the best match
       is the period (a later one is a multiple of it). */
    for (unsigned k = 0; k < LAGS; k++) {
        score[k] = (int16_t)match(x, FIRST + k, 512, shift);
        if (score[k] > best)
            best = score[k];
    }
    if (best < 2048) /* below 0.5: no clear pitch */
        return 0;
    for (unsigned k = 0; k < LAGS; k++)
        if (score[k] >= best - best / 20 && (k + 1 == LAGS || score[k] >= score[k + 1]))
            return (FIRST + k) * 4u;
    return 0;
}

uint32_t wt_conv_fine_period(const int16_t *x, uint32_t coarse)
{
    /* Every lag within 4 samples of the coarse period, matched over one period, then a parabola through the best three. */
    unsigned shift = scale_of(x, 2 * coarse + 16), lag = coarse,
             n = coarse > 8 ? coarse - 8 : coarse;
    int32_t best = 0, fine[3];
    for (unsigned l = coarse - 4; l <= coarse + 4; l++) {
        int32_t m = match(x, l, n, shift);
        if (m > best) {
            best = m;
            lag = l;
        }
    }
    fine[0] = match(x, lag - 1, n, shift);
    fine[1] = best;
    fine[2] = match(x, lag + 1, n, shift);
    int32_t den = fine[0] - 2 * fine[1] + fine[2];
    int32_t off =
        den < 0 ? (fine[0] - fine[2]) * 128 / den : 0; /* -128 .. 128: half a sample each way */
    return (uint32_t)((int32_t)(lag << 8) + (off < -128 ? -128 : off > 128 ? 128 : off));
}

/* x at position pos (Q16), Catmull-Rom through the four samples around it; the caller keeps 1 <= pos >> 16 < count - 2. */
static int32_t cubic(const int16_t *x, uint32_t pos)
{
    const int16_t *p = x + (pos >> 16);
    int32_t t = (int32_t)(pos & 0xffffu) >> 1; /* Q15 */
    int32_t a = (-p[-1] + 3 * p[0] - 3 * p[1] + p[2]) / 2,
            b = (2 * p[-1] - 5 * p[0] + 4 * p[1] - p[2]) / 2, c = (p[1] - p[-1]) / 2;
    int32_t v = (int32_t)(((int64_t)a * t) >> 15) + b;
    v = (int32_t)(((int64_t)v * t) >> 15) + c;
    return (int32_t)(((int64_t)v * t) >> 15) + p[0];
}

/* The cycle from the second read: two periods and 16 samples from the frame's place, near the period of the coarse read. */
static void pitch_frame(wt_conv *c, wt_work *w, const int16_t *x)
{
    uint32_t period = wt_conv_fine_period(x, c->coarse), start = 1;
    c->period_q8 = period;
    /* The cycle starts at the first rising zero crossing, so the frames of a table line up. */
    for (uint32_t i = 1; i <= (period >> 8) + 1u; i++)
        if (x[i - 1] < 0 && x[i] >= 0) {
            start = i;
            break;
        }
    /* One period resampled to 2048 points; the step from its end to its start is spread over the cycle so it closes. */
    uint32_t step = period << 8 >> 11; /* period / 2048, Q16 */
    int32_t gap = cubic(x, (start << 16) + (period << 8)) - x[start];
    for (unsigned i = 0; i < WAVE_FRAME; i++) {
        int32_t v = cubic(x, (start << 16) + i * step) - gap * (int32_t)i / WAVE_FRAME;
        c->cycle[i] = (int16_t)(v > 32767 ? 32767 : v < -32768 ? -32768 : v);
    }
    wt_analyse(w, c->cycle);
    /* A cycle of p samples holds p / 2 harmonics: what the resampling left above them is not the sample's. */
    for (unsigned h = (period >> 9) + 1u; h < WT_HARMONICS; h++)
        w->hre[h] = w->him[h] = 0;
}

static void spectral_frame(wt_work *w, const int16_t *x)
{
    for (unsigned i = 0; i < WAVE_FRAME; i++) {
        /* Hann: (1 - cos) / 2, Q30 */
        int32_t hann =
            (int32_t)((((int64_t)1 << 30) - w->sn[(i + WAVE_FRAME / 4) % WAVE_FRAME]) >> 1);
        w->re[i] = (int32_t)(((int64_t)x[i] * hann) >> 30);
        w->im[i] = 0;
    }
    wt_fft(w, 11, 1);
    w->hre[0] = w->him[0] = 0;
    for (unsigned h = 1; h < WT_HARMONICS; h++) {
        /* The phase h^2 / 2048 of a turn (a chirp) keeps the crest of the cycle low. */
        uint32_t mag = wt_isqrt((uint64_t)((int64_t)w->re[h] * w->re[h]) +
                                (uint64_t)((int64_t)w->im[h] * w->im[h])) >>
                       3;
        unsigned p = (h * h) % WAVE_FRAME;
        w->hre[h] = (int32_t)(((int64_t)mag * w->sn[(p + WAVE_FRAME / 4) % WAVE_FRAME]) >> 30);
        w->him[h] = (int32_t)(((int64_t)mag * w->sn[p]) >> 30);
    }
}

int wt_conv_feed(wt_conv *c, wt_work *w, const int16_t *values)
{
    c->gain = 0;
    if (c->mode == WT_CONV_PITCH && c->stage == 0) {
        /* A place without a clear pitch takes the period of the frame before, or the longest one. */
        c->coarse = wt_conv_coarse_period(values);
        if (!c->coarse)
            c->coarse = c->period_q8 ? (c->period_q8 + 128u) >> 8 : WT_CONV_PERIOD_MAX;
        /* The fine search moves up to 4 samples off the coarse period: an inherited period stays in the range, so frame after frame
           of noise cannot walk it out of the request buffer or down to 0. */
        if (c->coarse < WT_CONV_PERIOD_MIN)
            c->coarse = WT_CONV_PERIOD_MIN;
        if (c->coarse > WT_CONV_PERIOD_MAX)
            c->coarse = WT_CONV_PERIOD_MAX;
        c->stage = 1;
        return 0;
    }
    if (c->mode == WT_CONV_PITCH) {
        pitch_frame(c, w, values);
        c->stage = 0;
    } else if (c->mode == WT_CONV_SPECTRAL)
        spectral_frame(w, values);
    else {
        wt_analyse(w, values);
        c->gain = WT_CONV_FRAMES_GAIN;
    }
    return 1;
}
