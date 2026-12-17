/* track_value: see track_value.h. */
#include "track_value.h"

#include "generators.h"
#include "name_hash.h"

#define HEADER 6u
#define GROUP_HEAD 5u
#define NAME 4u
#define VARINT_MAX 5u

static uint32_t get32(const uint8_t *p)
{
    return (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3];
}

static void put32(uint8_t *p, uint32_t v)
{
    p[0] = (uint8_t)(v >> 24);
    p[1] = (uint8_t)(v >> 16);
    p[2] = (uint8_t)(v >> 8);
    p[3] = (uint8_t)v;
}

/* The varint at `*at`: 1 and its value, with `*at` after it. 0 for one that runs past `len` or 32 bits. */
static int get_varint(const uint8_t *v, uint32_t len, uint32_t *at, int32_t *out)
{
    uint32_t u = 0;
    for (uint32_t i = 0; i < VARINT_MAX; ++i) {
        if (*at >= len)
            return 0;
        uint8_t b = v[(*at)++];
        if (i == VARINT_MAX - 1 && b > 0x0f)
            return 0;
        u |= (uint32_t)(b & 0x7f) << (7 * i);
        if (!(b & 0x80)) {
            *out = (int32_t)(u >> 1) ^ -(int32_t)(u & 1u);
            return 1;
        }
    }
    return 0;
}

static uint32_t put_varint(uint8_t *out, int32_t value)
{
    uint32_t u = (uint32_t)value << 1 ^ (uint32_t)(value >> 31);
    uint32_t n = 0;
    while (u >= 0x80) {
        out[n++] = (uint8_t)(u | 0x80);
        u >>= 7;
    }
    out[n++] = (uint8_t)u;
    return n;
}

/* The group at `at`: where it ends (0 when it is not whole), its generator and its parameter count. */
static uint32_t group_at(const uint8_t *v, uint32_t len, uint32_t at, uint32_t *generator,
                         uint32_t *count)
{
    if (at > len || len - at < GROUP_HEAD)
        return 0;
    *generator = get32(v + at);
    *count = v[at + 4];
    at += GROUP_HEAD;
    for (uint32_t i = 0; i < *count; ++i) {
        int32_t ignored;
        if (len - at < NAME)
            return 0;
        at += NAME;
        if (!get_varint(v, len, &at, &ignored))
            return 0;
    }
    return at;
}

int track_value_valid(const uint8_t *v, uint32_t len)
{
    if (len < HEADER || len > TRACK_VALUE_MAX || v[0] != TRACK_VALUE_VERSION)
        return 0;
    for (uint32_t at = HEADER; at < len;) {
        uint32_t generator, count;
        at = group_at(v, len, at, &generator, &count);
        if (!at)
            return 0;
    }
    return 1;
}

uint32_t track_value_on(const uint8_t *v)
{
    return v[1] & 1u;
}

uint32_t track_value_generator(const uint8_t *v)
{
    return get32(v + 2);
}

int track_value_param(const uint8_t *v, uint32_t len, uint32_t generator, uint32_t param,
                      int32_t *out)
{
    for (uint32_t at = HEADER; at < len;) {
        uint32_t g, count;
        uint32_t end = group_at(v, len, at, &g, &count);
        if (!end)
            return 0;
        if (g == generator) {
            uint32_t p = at + GROUP_HEAD;
            for (uint32_t i = 0; i < count; ++i) {
                uint32_t name = get32(v + p);
                p += NAME;
                int32_t value;
                get_varint(v, len, &p, &value);
                if (name == param) {
                    *out = value;
                    return 1;
                }
            }
            return 0; /* the first group of the generator decides */
        }
        at = end;
    }
    return 0;
}

static int declares(const dk_generator_info *g, uint32_t name)
{
    for (uint32_t i = 0; i < g->param_count; ++i) {
        if (generators_param_hash(g, i) == name)
            return 1;
    }
    return 0;
}

/* The group of g: the parameters of `stored`, then the parameters of the old group of g that g does not
 * declare (as far as they fit). An empty group is written too, so the order of choice is kept. */
static uint32_t build_group(const uint8_t *old, uint32_t len, const dk_generator_info *g,
                            const int32_t *values, uint32_t stored, uint8_t out[TRACK_VALUE_MAX],
                            uint32_t n)
{
    const uint32_t start = n;
    const uint32_t hash = name_hash(g->name);
    uint32_t count = 0;
    n += GROUP_HEAD;
    for (uint32_t i = 0; i < g->param_count; ++i) {
        if (!(stored >> i & 1u))
            continue;
        put32(out + n, generators_param_hash(g, i));
        n += NAME;
        n += put_varint(out + n, values[i]);
        ++count;
    }
    for (uint32_t at = HEADER; len && at < len;) {
        uint32_t group, old_count;
        uint32_t end = group_at(old, len, at, &group, &old_count);
        if (group == hash) {
            uint32_t p = at + GROUP_HEAD;
            for (uint32_t i = 0; i < old_count; ++i) {
                uint32_t from = p;
                uint32_t name = get32(old + p);
                int32_t ignored;
                p += NAME;
                get_varint(old, len, &p, &ignored);
                if (!declares(g, name) && n + (p - from) <= TRACK_VALUE_MAX) {
                    for (uint32_t b = from; b < p; ++b)
                        out[n++] = old[b];
                    ++count;
                }
            }
            break;
        }
        at = end;
    }
    put32(out + start, hash);
    out[start + 4] = (uint8_t)count;
    return n;
}

/* The groups of `old` other than the one of `except`, in their order, until one does not fit: the rest are
 * those of the generators chosen longest ago. */
static uint32_t copy_groups(const uint8_t *old, uint32_t len, uint32_t except,
                            uint8_t out[TRACK_VALUE_MAX], uint32_t n)
{
    for (uint32_t at = HEADER; at < len;) {
        uint32_t group, count;
        uint32_t end = group_at(old, len, at, &group, &count);
        if (group != except) {
            if (n + (end - at) > TRACK_VALUE_MAX)
                break;
            for (uint32_t b = at; b < end; ++b)
                out[n++] = old[b];
        }
        at = end;
    }
    return n;
}

uint32_t track_value_with_on(const uint8_t *v, uint32_t len, uint32_t on,
                             uint8_t out[TRACK_VALUE_MAX])
{
    if (!track_value_valid(v, len))
        return 0;
    for (uint32_t i = 0; i < len; ++i)
        out[i] = v[i];
    out[1] = (uint8_t)((out[1] & ~1u) | (on ? 1u : 0u));
    return len;
}

uint32_t track_value_build(const uint8_t *old, uint32_t len, uint32_t on,
                           const dk_generator_info *g, const int32_t *values, uint32_t stored,
                           uint8_t out[TRACK_VALUE_MAX])
{
    if (!track_value_valid(old, len))
        len = 0;
    const uint32_t hash = name_hash(g->name);
    out[0] = TRACK_VALUE_VERSION;
    out[1] = on ? 1u : 0u;
    put32(out + 2, hash);
    uint32_t n = build_group(old, len, g, values, stored, out, HEADER);
    return copy_groups(old, len, hash, out, n);
}
