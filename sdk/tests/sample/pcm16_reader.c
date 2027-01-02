/* dk_pcm16_read against the case table of every reader (reader_cases.txt), and against a reference that walks one position in 64 bits, over random regions, cursors and
   rates near and far from the edges. */
#include <dk/peer/pcm16_reader.h>
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define FRAMES 4096

static uint32_t seed = 0x2545f491u;
static uint32_t next_random(uint32_t below)
{
    seed ^= seed << 13;
    seed ^= seed >> 17;
    seed ^= seed << 5;
    return seed % below;
}

/* The cases, on a sample whose frame i holds i: a value then tells the place it was read at. A loop may begin after the start of its piece. */
static int table(const char *path)
{
    static int16_t ramp[FRAMES];
    for (int i = 0; i < FRAMES; ++i)
        ramp[i] = (int16_t)i;
    FILE *f = fopen(path, "r");
    assert(f);
    char line[256], name[64], loop[16], dir, ends[8];
    int cases = 0, length, start, end, used;
    double rate, first;
    while (fgets(line, sizeof line, f)) {
        if (line[0] == '#' || line[0] == '\n')
            continue;
        assert(sscanf(line, "%63s %d %d %d %15s %c %lf %lf | %7s |%n", name, &length, &start, &end,
                      loop, &dir, &rate, &first, ends, &used) == 9);
        const int looped = strcmp(loop, "-") != 0, reverse = dir == 'r';
        const int back = looped ? atoi(loop) : start;
        assert(length <= FRAMES && end <= length && back >= start);
        const dk_pcm16_region region = {start, end, (uint32_t)looped, back};
        const uint32_t at = (uint32_t)(first * 65536);
        dk_pcm16_cursor c = {(int32_t)(at >> 16), at & 0xffff};
        int32_t out[DK_BLOCK];
        const uint32_t done = dk_pcm16_read(ramp, (uint32_t)length, &c, &region,
                                            (uint32_t)(rate * 65536), (uint32_t)reverse, out);
        const int sounds = strcmp(ends, "on") ? atoi(ends) : DK_BLOCK;
        assert(done == (strcmp(ends, "on") != 0));
        for (int i = sounds; i < DK_BLOCK; ++i)
            assert(out[i] == 0);
        int n, more;
        double place;
        for (const char *p = line + used; sscanf(p, " %d:%lf%n", &n, &place, &more) == 2;
             p += more) {
            const int32_t want = (int32_t)(place * 65536);
            if (n == DK_BLOCK) {
                assert(c.index * 65536 + (int32_t)c.frac == want);
                continue;
            }
            const int32_t i = want >> 16, part = want & 0xffff;
            const int32_t after = i + 1 < end ? i + 1 : looped && !reverse ? back : end - 1;
            if (out[n] != i * 65536 + (after - i) * part) {
                fprintf(stderr, "%s: output %d is not the place %f\n", name, n, place);
                abort();
            }
        }
        ++cases;
    }
    fclose(f);
    return cases;
}

/* Regions that leave the sample: the buffer has the length of the sample, so a read outside it stops the run (the sanitizer). The values are those of a
   sample whose first and last frames go on. */
static void outside(void)
{
    enum { SIZE = 64, AROUND = 4096 };
    static int16_t wide[SIZE + 2 * AROUND];
    int16_t *tight = malloc(SIZE * sizeof *tight);
    assert(tight);
    for (int i = 0; i < SIZE; ++i)
        tight[i] = (int16_t)next_random(65536);
    for (int i = -AROUND; i < SIZE + AROUND; ++i)
        wide[AROUND + i] = tight[i < 0 ? 0 : i >= SIZE ? SIZE - 1 : i];
    for (int round = 0; round < 20000; ++round) {
        dk_pcm16_region r;
        r.lo = (int32_t)next_random(3 * SIZE) - SIZE;
        r.hi = r.lo + 1 + (int32_t)next_random(2 * SIZE);
        r.loop = next_random(2);
        r.first = r.lo + (int32_t)next_random((uint32_t)(r.hi - r.lo));
        const uint32_t reverse = next_random(2), rate = 1 + next_random(1u << 18);
        dk_pcm16_cursor c = {r.lo + (int32_t)next_random((uint32_t)(r.hi - r.lo)),
                             next_random(65536)};
        /* the same read over a buffer that has those frames */
        dk_pcm16_cursor at = {c.index + AROUND, c.frac};
        const dk_pcm16_region moved = {r.lo + AROUND, r.hi + AROUND, r.loop, r.first + AROUND};
        int32_t got[DK_BLOCK], want[DK_BLOCK];
        const uint32_t done = dk_pcm16_read(tight, SIZE, &c, &r, rate, reverse, got);
        assert(dk_pcm16_read(wide, SIZE + 2 * AROUND, &at, &moved, rate, reverse, want) == done);
        assert(!memcmp(got, want, sizeof got));
        assert(c.index + AROUND == at.index && c.frac == at.frac);
    }
    int32_t none[DK_BLOCK];
    dk_pcm16_cursor c = {0, 0};
    const dk_pcm16_region r = {0, 8, 0, 0};
    assert(dk_pcm16_read(tight, 0, &c, &r, 65536, 0, none) == 1);
    for (int i = 0; i < DK_BLOCK; ++i)
        assert(none[i] == 0);
    free(tight);
}

int main(void)
{
    outside();
    assert(table("sdk/tests/sample/reader_cases.txt") == 26);
    static int16_t pcm[FRAMES];
    for (int i = 0; i < FRAMES; ++i)
        pcm[i] = (int16_t)next_random(65536);
    for (int round = 0; round < 200000; ++round) {
        dk_pcm16_region r;
        r.lo = (int32_t)next_random(FRAMES - 1);
        r.hi = r.lo + 1 + (int32_t)next_random((uint32_t)(FRAMES - r.lo));
        if (next_random(4) == 0 && r.hi - r.lo > 40)
            r.hi = r.lo + 1 + (int32_t)next_random(40);
        r.loop = next_random(2);
        const uint32_t reverse = next_random(2);
        r.first = next_random(2) ? r.lo + (int32_t)next_random((uint32_t)(r.hi - r.lo)) : r.lo;
        const uint32_t rate =
            next_random(4) == 0 ? 1 + next_random(64u << 16) : 1 + next_random(1u << 18);
        dk_pcm16_cursor c = {r.lo + (int32_t)next_random((uint32_t)(r.hi - r.lo)),
                             next_random(65536)};

        int64_t at = (int64_t)c.index * 65536 + c.frac;
        int32_t want[DK_BLOCK] = {0};
        uint32_t want_done = 0;
        for (int i = 0; i < DK_BLOCK && !want_done; ++i) {
            int32_t index = (int32_t)(at / 65536), after = index + 1;
            const int64_t frac = at % 65536;
            if (r.loop && !reverse && after >= r.hi)
                after = r.first;
            else if (after > r.hi - 1)
                after = r.hi - 1;
            want[i] = (int32_t)(pcm[index] * (65536 - frac) + pcm[after] * frac);
            at += reverse ? -(int64_t)rate : (int64_t)rate;
            const int64_t first = (int64_t)r.lo * 65536, end = (int64_t)r.hi * 65536;
            const int64_t back = (int64_t)r.first * 65536;
            const int64_t bottom = r.loop && reverse ? back : first;
            if (at < bottom || at >= end) {
                if (r.loop && r.hi - r.first >= 2)
                    at += at >= end ? back - end : end - back;
                want_done = at < bottom || at >= end;
            }
        }

        int32_t got[DK_BLOCK];
        const uint32_t done = dk_pcm16_read(pcm, FRAMES, &c, &r, rate, reverse, got);
        assert(done == want_done);
        for (int i = 0; i < DK_BLOCK; ++i)
            assert(got[i] == want[i]);
        if (!done)
            assert((int64_t)c.index * 65536 + c.frac == at);
    }
    return 0;
}
