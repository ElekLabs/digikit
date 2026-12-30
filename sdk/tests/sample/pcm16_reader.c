/* dk_pcm16_read against a reference that walks one position in 64 bits, over random regions, cursors and rates near and far from the edges. */
#include <dk/peer/pcm16_reader.h>
#include <assert.h>
#include <stdint.h>

#define FRAMES 4096

static uint32_t seed = 0x2545f491u;
static uint32_t next_random(uint32_t below)
{
    seed ^= seed << 13;
    seed ^= seed >> 17;
    seed ^= seed << 5;
    return seed % below;
}

int main(void)
{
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
                after = r.lo;
            else if (after > r.hi - 1)
                after = r.hi - 1;
            want[i] = (int32_t)(pcm[index] * (65536 - frac) + pcm[after] * frac);
            at += reverse ? -(int64_t)rate : (int64_t)rate;
            const int64_t first = (int64_t)r.lo * 65536, end = (int64_t)r.hi * 65536;
            if (at < first || at >= end) {
                if (r.loop && r.hi - r.lo >= 2)
                    at += at >= end ? first - end : end - first;
                want_done = at < first || at >= end;
            }
        }

        int32_t got[DK_BLOCK];
        const uint32_t done = dk_pcm16_read(pcm, &c, &r, rate, reverse, got);
        assert(done == want_done);
        for (int i = 0; i < DK_BLOCK; ++i)
            assert(got[i] == want[i]);
        if (!done)
            assert((int64_t)c.index * 65536 + c.frac == at);
    }
    return 0;
}
