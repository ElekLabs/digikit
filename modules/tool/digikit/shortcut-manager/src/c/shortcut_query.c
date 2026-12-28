/* shortcut_query: see shortcut_query.h. */
#include "shortcut_query.h"

#include <dk/shared/keys.h>

#define GROUPS (DK_KEYGROUP_ENCODER_PUSH - DK_KEYGROUP_BASE)

uint32_t shortcut_query_text(char *out, uint32_t capacity, const char *in, uint32_t size)
{
    uint32_t n = 0;
    for (; n + 1 < capacity && n < size && in[n]; n++)
        out[n] = in[n];
    out[n] = 0;
    return n;
}

/* Whether the device has `code`, and its keys. The check needs a pair, so the key is asked with a hold key that every device has and that is not it. */
static int on_device(shortcut_probe probe, uint32_t code, shortcut_key *out)
{
    dk_shortcut_check c;
    const uint32_t hold = code == DK_KEY_FUNC ? DK_KEY_TRK : DK_KEY_FUNC;
    if (probe(hold, code, &c) != 0 || (c.flags & DK_SHORTCUT_CAPTURE_INACTIVE))
        return 0;
    out->code = code;
    out->first = c.press;
    out->count = c.press_count;
    return 1;
}

/* The next key or group of the device at or after `*at` in the order of the list: 1 and `*out`, or 0 at the end. `seen` holds the groups that were taken. */
typedef struct walk {
    uint32_t at; /* the next candidate: 1 to DK_KEY_COUNT, then the groups */
    uint32_t groups;
    shortcut_key seen[GROUPS];
} walk;

static int step(shortcut_probe probe, walk *w, shortcut_key *out)
{
    for (; w->at <= DK_KEY_COUNT + GROUPS; w->at++) {
        const int single = w->at <= DK_KEY_COUNT;
        const uint32_t code = single ? w->at : DK_KEYGROUP_BASE + (w->at - DK_KEY_COUNT);
        if (!on_device(probe, code, out))
            continue;
        out->hold = (uint8_t)single;
        out->press = 1;
        if (!single) {
            uint32_t i = 0;
            while (i < w->groups &&
                   (w->seen[i].first != out->first || w->seen[i].count != out->count))
                i++;
            if (i < w->groups)
                continue;
            w->seen[w->groups].first = out->first;
            w->seen[w->groups].count = out->count;
            w->groups++;
        }
        w->at++;
        return 1;
    }
    return 0;
}

uint32_t shortcut_query_keys(shortcut_probe probe, uint32_t first, shortcut_key *out, uint32_t max,
                             uint32_t *next)
{
    walk w;
    w.at = 1;
    w.groups = 0;
    shortcut_key key;
    uint32_t index = 0, n = 0;
    *next = 0;
    while (step(probe, &w, &key)) {
        if (index++ < first)
            continue;
        if (n == max) {
            *next = first + max;
            break;
        }
        out[n++] = key;
    }
    return n;
}

uint32_t shortcut_query_code(shortcut_probe probe, uint32_t press, uint32_t count)
{
    if (count <= 1)
        return press;
    shortcut_key key;
    for (uint32_t code = DK_KEYGROUP_BASE + 1; code <= DK_KEYGROUP_BASE + GROUPS; code++)
        if (on_device(probe, code, &key) && key.first == press && key.count == count)
            return code;
    return 0;
}
