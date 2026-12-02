/* map_scan.c: see map_scan.h. Every function follows the method of the same name in tests/xfade_map.py. */
#include "map_scan.h"

#define HOP 64
#define MINGAP 4
#define FLOOR (6 * 64)
#define NEAR 256
#define REPEAT 2048
#define LATE 5
#define HIST XFADE_SCAN_HIST
#define RING XFADE_SCAN_RING

static uint32_t umax(uint32_t a, uint32_t b)
{
    return a > b ? a : b;
}

static uint32_t h(const xfade_scan *s, int32_t k, unsigned b)
{
    return s->hist[(uint32_t)k % HIST][b];
}

void xfade_scan_init(xfade_scan *s, uint32_t cap)
{
    uint8_t *p = (uint8_t *)s;
    for (uint32_t i = 0; i < sizeof(*s); i++)
        p[i] = 0;
    s->cap = cap < XFADE_SCAN_CAP ? cap : XFADE_SCAN_CAP;
    s->last = -MINGAP;
    s->lastpos = -REPEAT;
    s->refr = 16;
}

static void final(xfade_scan *s, int32_t horizon)
{
    while (s->npend && (int32_t)(s->pend[0] & 0x0fffffffu) < horizon && !s->full) {
        uint32_t w = s->pend[0], pos = w & 0x0fffffffu, st = w >> 28;
        s->npend--;
        for (uint32_t i = 0; i < s->npend; i++)
            s->pend[i] = s->pend[i + 1];
        if (s->count) {
            uint32_t lp = s->out[s->count - 1] & 0x0fffffffu, ls = s->out[s->count - 1] >> 28;
            if ((int32_t)(pos - lp) < NEAR) {
                s->out[s->count - 1] = lp | umax(ls, st) << 28;
                continue;
            }
        }
        if (s->count >= s->cap) {
            s->covered = pos;
            s->full = 1;
            return;
        }
        s->out[s->count++] = pos | st << 28;
    }
}

static void push(xfade_scan *s, uint32_t pos, uint32_t strength)
{
    uint32_t i = s->npend;
    while (i && (s->pend[i - 1] & 0x0fffffffu) > pos) {
        s->pend[i] = s->pend[i - 1];
        i--;
    }
    s->pend[i] = pos | strength << 28;
    s->npend++;
    if (s->npend > XFADE_SCAN_PEND)
        final(s, (int32_t)(s->pend[0] & 0x0fffffffu) + 1);
}

static int repeat(const xfade_scan *s, uint32_t end, int32_t gap)
{
    int32_t a[64], ea = 0;
    if (end > s->n)
        return 0;
    for (int i = 0; i < 64; i++) {
        a[i] = s->ring[(end - 256 + 4 * (uint32_t)i) & (RING - 1)] >> 4;
        ea += a[i] * a[i];
    }
    for (int32_t lag = gap - 64; lag <= gap + 64; lag += 2) {
        int32_t c = 0, eb = 0;
        uint32_t sh = 0, uc, e1, e2;
        if ((int32_t)end - 256 - lag < 0 || lag + 256 > (int32_t)RING)
            continue;
        for (int i = 0; i < 64; i++) {
            int32_t v = s->ring[(end - 256 - (uint32_t)lag + 4 * (uint32_t)i) & (RING - 1)] >> 4;
            c += a[i] * v;
            eb += v * v;
        }
        if (c <= 0)
            continue;
        while ((((uint32_t)c | (uint32_t)ea | (uint32_t)eb) >> sh) >= 4096)
            sh++;
        uc = (uint32_t)c >> sh;
        e1 = (uint32_t)ea >> sh;
        e2 = (uint32_t)eb >> sh;
        if (25 * uc * uc >= 16 * e1 * e2 && e1 && e2)
            return 1;
    }
    return 0;
}

static void hard(xfade_scan *s, int32_t k)
{
    uint32_t sum[3], r[3] = {0, 0, 0}, cr[3] = {0, 0, 0}, subs[24], top = 0, thr, j, ratio = 0,
                     band = 0;
    int32_t lo, hi, k0, pos, gap;
    int is_hard = k == 0, level = 0, mask = 0, first = 1;
    if (k - s->last < MINGAP)
        return;
    for (unsigned b = 0; b < 3; b++)
        sum[b] = h(s, k, b) + h(s, k + 1, b);
    if (sum[0] < 2 * FLOOR)
        return;
    lo = k - 9 > 0 ? k - 9 : 0;
    hi = k - 1 > 0 ? k - 1 : 0;
    for (unsigned b = 0; b < 3; b++) {
        if (hi > lo) {
            uint32_t t = 0;
            for (int32_t i = lo; i < hi; i++)
                t += h(s, i, b);
            r[b] = 2 * (t / (uint32_t)(hi - lo));
        }
        for (int32_t i = k - 33 > 0 ? k - 33 : 0; i < k - 2; i++)
            cr[b] = umax(cr[b], h(s, i, b) + h(s, i + 1, b));
    }
    for (unsigned b = 0; b < 3; b++) {
        int32_t t = (int32_t)sum[b] - 2 * FLOOR;
        if (t > (int32_t)(3 * r[b]) && 2 * t > (int32_t)(3 * cr[b])) {
            is_hard = 1;
            if (b == 0)
                level = 1;
        }
        if (b && 2 * t > (int32_t)(3 * umax(r[b], cr[b])))
            mask = 1;
    }
    if (!(is_hard || mask))
        return;
    for (unsigned b = 0; b < 3; b++) {
        uint32_t q = (16 * sum[b]) / umax(r[b], 2 * FLOOR);
        if (first || q > ratio) {
            ratio = q;
            band = b;
            first = 0;
        }
    }
    /* the frame: the first sub-sum of the strongest band, from the hop before k */
    k0 = k - 1 > 0 ? k - 1 : 0;
    j = 0;
    for (int32_t i = k0; i < k + 2; i++)
        for (unsigned q = 0; q < 8; q++) {
            subs[j] = s->subs[(uint32_t)i % 8][band][q];
            top = umax(top, subs[j]);
            j++;
        }
    thr = umax(top / 6, (3 * r[band]) / 16);
    for (uint32_t q = j, i = 0; i < q; i++)
        if (subs[i] >= thr || i == q - 1) {
            j = i;
            break;
        }
    pos = k0 * HOP + (int32_t)j * 8;
    gap = pos - s->lastpos;
    {
        uint32_t m = 0;
        for (uint32_t i = 0; i < s->nhard; i++)
            if (k - s->hard_hops[i] < 32)
                s->hard_hops[m++] = s->hard_hops[i];
        if (m == HIST) { /* (cannot be: one candidate a hop, 32 hops kept) */
            for (uint32_t i = 1; i < m; i++)
                s->hard_hops[i - 1] = s->hard_hops[i];
            m--;
        }
        s->hard_hops[m++] = pos / HOP;
        s->nhard = m;
    }
    if (k && !level && gap >= NEAR && gap < REPEAT && repeat(s, (uint32_t)(k + 6) * HOP, gap))
        return; /* (no soft onset there either) */
    s->last = k;
    s->lastpos = pos;
    push(s, (uint32_t)pos, ratio >> 4 < 15 ? ratio >> 4 : 15);
}

static void soft(xfade_scan *s, int32_t k)
{
    uint32_t s8a = 0, s8e = 0;
    if (k < 8)
        return;
    for (int32_t i = k - 7; i <= k; i++) {
        s8a += h(s, i, 0);
        s8e += h(s, i, 1);
    }
    for (uint32_t i = 0; i < s->nhard; i++)
        if (k - s->hard_hops[i] >= -2 && k - s->hard_hops[i] < 16) {
            if (s->refr < 1)
                s->refr = 1;
            break;
        }
    if (!s->refr && s->se1 &&
        (2 * ((int32_t)s8e - 8 * FLOOR) > (int32_t)(3 * s->se1) ||
         2 * ((int32_t)s8a - 8 * FLOOR) > (int32_t)(3 * s->sa1))) {
        int32_t j = 7;
        uint32_t ratio;
        for (int32_t i = 0; i < 8; i++)
            if (16 * h(s, k - 7 + i, 1) > 3 * s->se1 || 16 * h(s, k - 7 + i, 0) > 3 * s->sa1) {
                j = i;
                break;
            }
        ratio = umax((16 * s8e) / umax(s->se1, 1), (16 * s8a) / umax(s->sa1, 1));
        push(s, (uint32_t)(k - 7 + j) * HOP, ratio >> 4 < 15 ? ratio >> 4 : 15);
        s->refr = 16;
    }
    s->sde = umax(s8e, s->sde - (s->sde >> 6));
    s->sda = umax(s8a, s->sda - (s->sda >> 6));
    if (s->refr) {
        s->refr--;
        s->se1 = s->sde;
        s->sa1 = s->sda;
        s->se0 = s->sde;
        s->sa0 = s->sda;
    } else if (k % 8 == 0) {
        s->se1 = s->se0;
        s->sa1 = s->sa0;
        s->se0 = s->sde;
        s->sa0 = s->sda;
    }
}

static void hop(xfade_scan *s)
{
    int32_t k = (int32_t)s->hops;
    for (unsigned b = 0; b < 3; b++) {
        uint32_t t = 0;
        for (unsigned q = 0; q < 8; q++) {
            t += s->sub[b][q];
            s->subs[(uint32_t)k % 8][b][q] = s->sub[b][q];
            s->sub[b][q] = 0;
        }
        s->hist[(uint32_t)k % HIST][b] = t;
    }
    s->hops = (uint32_t)k + 1;
    if (k >= LATE)
        hard(s, k - LATE);
    if (k >= LATE + 3)
        soft(s, k - LATE - 3);
    final(s, (k - 32) * HOP);
}

int xfade_scan_feed(xfade_scan *s, const uint8_t *pcm, uint32_t frames, uint32_t channels)
{
    for (uint32_t i = 0; i < frames && !s->full; i++) {
        int32_t v = (int16_t)(uint16_t)(pcm[0] << 8 | pcm[1]), d1, d2;
        uint32_t j = (s->n & (HOP - 1)) >> 3;
        if (channels == 2)
            v = (v + (int16_t)(uint16_t)(pcm[2] << 8 | pcm[3])) >> 1;
        pcm += 2 * channels;
        if (!s->n)
            s->p1 = s->p2 = v;
        d1 = v - s->p1;
        d2 = d1 - (s->p1 - s->p2);
        s->p2 = s->p1;
        s->p1 = v;
        s->sub[0][j] += (uint32_t)(v < 0 ? -v : v);
        s->sub[1][j] += (uint32_t)(d1 < 0 ? -d1 : d1);
        s->sub[2][j] += (uint32_t)(d2 < 0 ? -d2 : d2);
        s->ring[s->n & (RING - 1)] = (int16_t)v;
        s->n++;
        if (!(s->n & (HOP - 1)))
            hop(s);
    }
    return !s->full;
}

void xfade_scan_finish(xfade_scan *s)
{
    if (!s->full) {
        int32_t hops = (int32_t)s->hops;
        for (int32_t k = hops - LATE > 0 ? hops - LATE : 0; k < hops - 1; k++)
            hard(s, k);
        for (int32_t k = hops - LATE - 3 > 0 ? hops - LATE - 3 : 0; k < hops; k++)
            soft(s, k);
        final(s, (int32_t)s->n + 1);
    }
    if (!s->full)
        s->covered = s->n;
    s->full = 1;
}
