/* Host test of the table builder (src/wt.c, wt_gen.c, wt_conv.c): the FFT round trip, the band limit of every level, the generator's
   reproducibility and smoothness, and the three conversions on synthetic samples. `wt-host --rig FILE` also writes the table the rig
   cases play (tests/rig/ref/saw-square.i16, see tests/rig_refs_gen.py). */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "wt_conv.h"
#include "wt_gen.h"

static wt_work w;
static wt_gen gen;
static wt_conv conv;
static int16_t table[WAVE_MAX_FRAMES * WAVE_MIP_FRAME], other[WAVE_MAX_FRAMES * WAVE_MIP_FRAME];
static int16_t sample[96000];
static int failed;

#define CHECK(cond, ...)                                                                           \
    do {                                                                                           \
        if (!(cond)) {                                                                             \
            fprintf(stderr, "FAIL %s:%d: ", __FILE__, __LINE__);                                   \
            fprintf(stderr, __VA_ARGS__);                                                          \
            fprintf(stderr, "\n");                                                                 \
            failed = 1;                                                                            \
        }                                                                                          \
    } while (0)

static const double PI = 3.14159265358979323846;

/* A request of wt_conv_request read from `sample` (n samples) as the module reads the pool: value k is the sum of the lowest value below
   0 and the highest above 0 of its `step` samples; past the end 0. */
static const int16_t *request(wt_conv *c, unsigned j, unsigned n, uint32_t *first_out)
{
    static int16_t values[WT_CONV_BUFFER];
    uint32_t first, count, step;
    wt_conv_request(c, j, &first, &count, &step);
    if (count > WT_CONV_BUFFER) {
        fprintf(stderr, "FAIL a request of %u values\n", count);
        exit(1);
    }
    for (uint32_t k = 0; k < count; k++) {
        int lo = 0, hi = 0;
        for (uint32_t i = first + k * step; i < first + (k + 1) * step && i < n; i++) {
            lo = sample[i] < lo ? sample[i] : lo;
            hi = sample[i] > hi ? sample[i] : hi;
        }
        values[k] = (int16_t)(lo + hi);
    }
    if (first_out)
        *first_out = first;
    return values;
}

/* Frame j of the table from `sample`, by requests until the frame is fed; stored into `table`. */
static void convert(wt_conv *c, unsigned frames, unsigned j, unsigned n)
{
    while (!wt_conv_feed(c, &w, request(c, j, n, 0)))
        ;
    wt_store(&w, table, frames, j, c->gain);
}

/* Amplitude of harmonic h in `size` samples. */
static double harmonic(const int16_t *x, unsigned size, unsigned h)
{
    double re = 0, im = 0;
    for (unsigned i = 0; i < size; i++) {
        re += x[i] * cos(2 * PI * h * i / size);
        im += x[i] * sin(2 * PI * h * i / size);
    }
    return 2 * sqrt(re * re + im * im) / size;
}

static void saw(int16_t *x, unsigned harmonics, double amp)
{
    for (unsigned i = 0; i < WAVE_FRAME; i++) {
        double v = 0;
        for (unsigned h = 1; h <= harmonics; h++)
            v += sin(2 * PI * h * i / WAVE_FRAME) / h;
        x[i] = (int16_t)lrint(amp * v);
    }
}

static void square(int16_t *x, unsigned harmonics, double amp)
{
    for (unsigned i = 0; i < WAVE_FRAME; i++) {
        double v = 0;
        for (unsigned h = 1; h <= harmonics; h += 2)
            v += sin(2 * PI * h * i / WAVE_FRAME) / h;
        x[i] = (int16_t)lrint(amp * v);
    }
}

static const int16_t *level(const int16_t *t, unsigned n, unsigned k, unsigned j)
{
    return t + n * wt_level_cum(k) + j * wt_level_size(k);
}

static void test_format(void)
{
    uint32_t total = 0;
    for (unsigned k = 0; k < WAVE_LEVELS; k++) {
        CHECK(wt_level_cum(k) == total, "cum(%u) = %u, want %u", k, wt_level_cum(k), total);
        total += wt_level_size(k);
    }
    CHECK(total == WAVE_MIP_FRAME, "a frame with its levels is %u samples", total);
}

static void test_levels(void)
{
    int16_t frame[WAVE_FRAME];
    saw(frame, 1023, 12000);
    wt_analyse(&w, frame);
    wt_store(&w, table, 1, 0, 65536);
    int worst = 0;
    for (unsigned i = 0; i < WAVE_FRAME; i++) {
        int d = abs(table[i] - frame[i]);
        worst = d > worst ? d : worst;
    }
    CHECK(worst <= 2, "level 0 differs from the frame by %d", worst);
    for (unsigned k = 1; k < WAVE_LEVELS; k++) {
        unsigned size = wt_level_size(k), top = WT_HARMONICS >> k;
        const int16_t *x = level(table, 1, k, 0);
        for (unsigned h = 1; h <= top && h < size / 2; h += top > 8 ? top / 8 : 1) {
            double a = harmonic(x, size, h), want = 12000.0 / h;
            CHECK(fabs(a - want) < 4 + want * 0.002, "level %u harmonic %u: %.1f, want %.1f", k, h,
                  a, want);
        }
        for (unsigned h = top + 1; h < size / 2; h += 1 + size / 64) {
            double a = harmonic(x, size, h);
            CHECK(a < 1.0, "level %u holds harmonic %u above its limit %u: %.2f", k, h, top, a);
        }
    }
}

static void test_gen(void)
{
    for (unsigned j = 0; j < 16; j++) {
        wt_gen_begin(&gen, 1234, 16);
        wt_gen_frame(&gen, &w, j);
        wt_store(&w, table, 16, j, 0);
    }
    wt_gen_begin(&gen, 1234, 16);
    for (unsigned j = 0; j < 16; j++) {
        wt_gen_frame(&gen, &w, j);
        wt_store(&w, other, 16, j, 0);
    }
    CHECK(!memcmp(table, other, 16 * WAVE_MIP_FRAME * 2), "seed 1234 gives two different tables");
    wt_gen_begin(&gen, 1235, 16);
    wt_gen_frame(&gen, &w, 0);
    wt_store(&w, other, 16, 0, 0);
    CHECK(memcmp(table, other, WAVE_FRAME * 2), "seeds 1234 and 1235 give the same frame");
    for (unsigned j = 0; j < 16; j++) {
        const int16_t *x = level(table, 16, 0, j);
        int peak = 0;
        double step = 0, size = 0;
        for (unsigned i = 0; i < WAVE_FRAME; i++) {
            peak = abs(x[i]) > peak ? abs(x[i]) : peak;
            if (j) {
                double d = x[i] - (x - WAVE_FRAME)[i];
                step += d * d;
                size += (double)x[i] * x[i];
            }
        }
        CHECK(abs(peak - WT_PEAK) <= 4, "frame %u peaks at %d", j, peak);
        /* 15 steps cross 3 key spectra: a frame moves a fraction of the signal, never to an unrelated one */
        CHECK(!j || step < 0.5 * size, "frame %u jumps from the one before: %.2f of its energy", j,
              step / size);
        CHECK(harmonic(x, WAVE_FRAME, 300) < 1.0, "frame %u holds harmonic 300", j);
    }
}

static void test_frames(void)
{
    /* A standard wavetable file: 16 frames of 2048 samples, a saw that gains harmonics. 8 frames of it are every second frame... */
    for (unsigned j = 0; j < 16; j++)
        saw(sample + j * WAVE_FRAME, 4 + 8 * j, 15000);
    unsigned n = wt_conv_begin(&conv, WT_CONV_FRAMES, 64, 0, 16 * WAVE_FRAME);
    CHECK(n == 16, "16 whole frames give %u", n);
    for (unsigned j = 0; j < n; j++) {
        uint32_t first;
        request(&conv, j, 16 * WAVE_FRAME, &first);
        CHECK(first == j * WAVE_FRAME, "frame %u reads from %u", j, first);
        convert(&conv, n, j, 16 * WAVE_FRAME);
    }
    int worst = 0;
    for (unsigned i = 0; i < 16 * WAVE_FRAME; i++) {
        int d = abs(table[i] - sample[i] * 7 / 8);
        worst = d > worst ? d : worst;
    }
    CHECK(worst <= 2, "level 0 differs from the file by %d", worst);
    n = wt_conv_begin(&conv, WT_CONV_FRAMES, 8, 0, 16 * WAVE_FRAME);
    uint32_t first;
    request(&conv, 7, 16 * WAVE_FRAME, &first);
    CHECK(n == 8 && first == 15 * WAVE_FRAME, "8 of 16 frames end at frame %u", first / WAVE_FRAME);
    request(&conv, 3, 16 * WAVE_FRAME, &first);
    CHECK(first % WAVE_FRAME == 0, "a spread frame starts inside a file frame (%u)", first);
    CHECK(wt_conv_begin(&conv, WT_CONV_FRAMES, 8, 0, 2000) == 0,
          "a part below one frame is a table");
}

static void test_pitch(void)
{
    /* 2 s of a 220 Hz tone (period 218.18 samples) whose third harmonic fades in. */
    for (unsigned i = 0; i < 96000; i++) {
        double t = i / 48000.0, third = 0.5 * i / 96000.0;
        sample[i] =
            (int16_t)lrint(9000 * (sin(2 * PI * 220 * t) + third * sin(2 * PI * 660 * t + 1.0)));
    }
    unsigned n = wt_conv_begin(&conv, WT_CONV_PITCH, 8, 0, 96000);
    uint32_t coarse = wt_conv_coarse_period(request(&conv, 1, 96000, 0));
    CHECK(coarse >= 212 && coarse <= 224, "the coarse period of 220 Hz is %u samples", coarse);
    uint32_t period = wt_conv_fine_period(sample + 1000, 220);
    CHECK(abs((int)period - (int)lrint(48000.0 / 220 * 256)) < 64,
          "the period of 220 Hz is %.2f samples", period / 256.0);
    for (unsigned j = 0; j < n; j++)
        convert(&conv, n, j, 96000);
    double h1 = harmonic(table, WAVE_FRAME, 1), h3 = harmonic(level(table, n, 0, 7), WAVE_FRAME, 3),
           h1e = harmonic(level(table, n, 0, 7), WAVE_FRAME, 1);
    CHECK(h1 > 0.95 * WT_PEAK && harmonic(table, WAVE_FRAME, 3) < 0.05 * h1,
          "frame 0 is not the plain tone (h1 %.0f)", h1);
    CHECK(fabs(h3 / h1e - 0.5 * 7 / 8 * 92000 / 96000) < 0.08,
          "frame 7 holds the third harmonic at %.2f of the first", h3 / h1e);
    CHECK(harmonic(level(table, n, 0, 7), WAVE_FRAME, 2) < 0.03 * h1e,
          "the cycle of frame 7 does not close");
    /* noise has no period */
    unsigned s = 1;
    for (unsigned i = 0; i < 8192; i++) {
        s = s * 1103515245u + 12345u;
        sample[i] = (int16_t)(s >> 16);
    }
    wt_conv_begin(&conv, WT_CONV_PITCH, 8, 0, 96000);
    CHECK(wt_conv_coarse_period(request(&conv, 0, 96000, 0)) == 0, "noise has a period");
    /* 64 frames of noise: every frame inherits the period of the one before, which the fine search may move by 4 samples; the
       requests stay within the buffer (request() exits on a larger one) and the period within its range. */
    for (unsigned i = 0; i < 96000; i++) {
        s = s * 1103515245u + 12345u;
        sample[i] = (int16_t)(s >> 16);
    }
    n = wt_conv_begin(&conv, WT_CONV_PITCH, 64, 0, 96000);
    for (unsigned j = 0; j < n; j++) {
        convert(&conv, n, j, 96000);
        CHECK(conv.coarse >= WT_CONV_PERIOD_MIN && conv.coarse <= WT_CONV_PERIOD_MAX,
              "frame %u of noise reads a period of %u samples", j, conv.coarse);
    }
    /* a frame of rounding noise stays silent: it is not normalised up to the full level */
    int16_t quiet[WAVE_FRAME] = {0};
    quiet[5] = 1;
    wt_analyse(&w, quiet);
    wt_store(&w, table, 1, 0, 0);
    int loud = 0;
    for (unsigned i = 0; i < WAVE_FRAME; i++)
        loud = abs(table[i]) > loud ? abs(table[i]) : loud;
    CHECK(loud <= 1, "a silent frame is normalised to %d", loud);
}

static void test_spectral(void)
{
    /* Two tones on bins 20 and 50 of the 2048-point window: the cycle holds the harmonics 20 and 50 and little else. */
    for (unsigned i = 0; i < 96000; i++)
        sample[i] = (int16_t)lrint(8000 * sin(2 * PI * 20 * i / 2048.0) +
                                   4000 * sin(2 * PI * 50 * i / 2048.0));
    unsigned n = wt_conv_begin(&conv, WT_CONV_SPECTRAL, 8, 0, 96000);
    convert(&conv, n, 3, 96000);
    const int16_t *x = level(table, n, 0, 3);
    double a20 = harmonic(x, WAVE_FRAME, 20), a50 = harmonic(x, WAVE_FRAME, 50),
           a35 = harmonic(x, WAVE_FRAME, 35);
    CHECK(fabs(a50 / a20 - 0.5) < 0.02 && a35 < 0.01 * a20, "harmonics 20, 35, 50: %.0f %.0f %.0f",
          a20, a35, a50);
}

/* The rig's table: 3 frames with mips, a saw, a square and a sine, at 12000 (level 0 keeps 1023 harmonics). */
static int write_rig(const char *path)
{
    int16_t frame[WAVE_FRAME];
    FILE *f;
    saw(frame, 1023, 12000);
    wt_analyse(&w, frame);
    wt_store(&w, table, 3, 0, 65536);
    square(frame, 1023, 12000);
    wt_analyse(&w, frame);
    wt_store(&w, table, 3, 1, 65536);
    saw(frame, 1, 12000);
    wt_analyse(&w, frame);
    wt_store(&w, table, 3, 2, 65536);
    f = fopen(path, "wb");
    if (!f)
        return 1;
    for (unsigned i = 0; i < 3 * WAVE_MIP_FRAME; i++) {
        fputc(table[i] & 0xff, f);
        fputc((table[i] >> 8) & 0xff, f);
    }
    return fclose(f) != 0;
}

int main(int argc, char **argv)
{
    wt_init(&w);
    if (argc == 3 && !strcmp(argv[1], "--rig"))
        return write_rig(argv[2]);
    test_format();
    test_levels();
    test_gen();
    test_frames();
    test_pitch();
    test_spectral();
    return failed;
}
