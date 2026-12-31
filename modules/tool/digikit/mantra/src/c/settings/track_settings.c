/* track_settings: see track_settings.h. */
#include "track_settings.h"

#include "../generator/name_hash.h"

#define TRACKS_MAX 16u

static dk_settings *store;
static uint32_t track_count;

static void key_of(uint32_t track, char key[4])
{
    uint32_t n = 0;
    key[n++] = 't';
    if (track >= 10)
        key[n++] = (char)('0' + track / 10u);
    key[n++] = (char)('0' + track % 10u);
    key[n] = 0;
}

/* The length of the stored value of `track`, or 0 when it is not valid. */
static uint32_t load(uint32_t track, uint8_t v[TRACK_VALUE_MAX])
{
    char key[4];
    key_of(track, key);
    int32_t n = dk_settings_get(store, key, v, TRACK_VALUE_MAX);
    return n > 0 && track_value_valid(v, (uint32_t)n) ? (uint32_t)n : 0;
}

/* Sets bit i of `*stored` for each param that `v` has. */
static void read_values(const uint8_t *v, uint32_t len, const mantra_script *g,
                        int32_t out[SCRIPT_PARAMS_MAX], uint32_t *stored)
{
    const uint32_t hash = name_hash(g->name);
    *stored = 0;
    for (uint32_t i = 0; i < g->declared.param_count; ++i) {
        int32_t value;
        if (len && track_value_param(v, len, hash, mantra_script_param_hash(g, i), &value)) {
            out[i] = mantra_script_param_clamp(g, i, value);
            *stored |= 1u << i;
        } else {
            out[i] = g->declared.params[i].default_value;
        }
    }
}

static void decode(const uint8_t *v, uint32_t len, track_setting *out)
{
    out->on = 0;
    out->gone = 0;
    out->generator = script_store_at(0);
    if (len) {
        out->on = track_value_on(v);
        out->generator = script_store_find_hash(track_value_generator(v));
        out->gone = out->generator == 0;
    }
    for (uint32_t i = 0; i < SCRIPT_PARAMS_MAX; ++i)
        out->values[i] = 0;
    if (out->generator) {
        uint32_t stored;
        read_values(v, len, out->generator, out->values, &stored);
    }
}

void track_settings_init(dk_settings *settings, uint32_t tracks)
{
    store = settings;
    track_count = tracks < TRACKS_MAX ? tracks : TRACKS_MAX;
}

void track_settings_read(uint32_t track, track_setting *out)
{
    uint8_t v[TRACK_VALUE_MAX];
    uint32_t len = track < track_count ? load(track, v) : 0;
    decode(v, len, out);
}

uint32_t track_settings_track_revision(uint32_t track)
{
    if (track >= track_count)
        return 0;
    uint8_t v[TRACK_VALUE_MAX];
    char key[4];
    key_of(track, key);
    int32_t n = dk_settings_get(store, key, v, TRACK_VALUE_MAX);
    /* A missing or too long value has its own hash. */
    uint32_t h = name_hash_mix(NAME_HASH_START, n < 0 ? (uint8_t)0xff : (uint8_t)n);
    for (int32_t i = 0; i < n; ++i)
        h = name_hash_mix(h, v[i]);
    return h;
}

uint32_t track_settings_revision(void)
{
    uint32_t h = NAME_HASH_START;
    for (uint32_t t = 0; t < track_count; ++t) {
        const uint32_t r = track_settings_track_revision(t);
        for (uint32_t shift = 0; shift < 32u; shift += 8u)
            h = name_hash_mix(h, (uint8_t)(r >> shift));
    }
    return h;
}

static int32_t write(uint32_t track, const uint8_t *out, uint32_t n, uint32_t seen_revision,
                     track_set_result *result)
{
    if (seen_revision != track_settings_track_revision(track)) {
        *result = TRACK_SET_STALE;
        return DK_OK;
    }
    char key[4];
    key_of(track, key);
    int32_t r = dk_settings_put(store, key, out, n);
    if (r == DK_OK)
        *result = TRACK_SET_WRITTEN;
    return r;
}

/* Bit i of `given` selects `values[i]`. */
static int32_t set_values(uint32_t track, uint32_t on, const mantra_script *g,
                          const int32_t *values, uint32_t given, uint32_t seen_revision,
                          track_set_result *result)
{
    uint8_t old[TRACK_VALUE_MAX];
    const uint32_t old_len = load(track, old);
    int32_t want[SCRIPT_PARAMS_MAX] = {0, 0, 0, 0};
    uint32_t stored;
    read_values(old, old_len, g, want, &stored);
    const uint32_t before = stored;
    for (uint32_t i = 0; i < g->declared.param_count; ++i) {
        if (!((given >> i) & 1u))
            continue;
        want[i] = mantra_script_param_clamp(g, i, values[i]);
        stored |= 1u << i;
    }
    track_setting now;
    decode(old, old_len, &now);
    /* To store a default is a change. */
    int same = now.on == (on ? 1u : 0u) && now.generator == g && stored == before;
    for (uint32_t i = 0; same && i < g->declared.param_count; ++i)
        same = now.values[i] == want[i];
    if (same) {
        *result = TRACK_SET_SAME;
        return DK_OK;
    }
    uint8_t out[TRACK_VALUE_MAX];
    uint32_t n = track_value_build(old, old_len, on, g, want, stored, out);
    return write(track, out, n, seen_revision, result);
}

int32_t track_settings_set(uint32_t track, uint32_t on, const mantra_script *g,
                           const int32_t *values, uint32_t given, uint32_t seen_revision,
                           track_set_result *result)
{
    if (track >= track_count)
        return DK_E_RANGE;
    if (!g)
        return DK_E_NOT_FOUND;
    if (given > g->declared.param_count)
        return DK_E_RANGE;
    return set_values(track, on, g, values, (1u << given) - 1u, seen_revision, result);
}

int32_t track_settings_set_param(uint32_t track, uint32_t on, const mantra_script *g,
                                 uint32_t param, int32_t value, uint32_t seen_revision,
                                 track_set_result *result)
{
    int32_t values[SCRIPT_PARAMS_MAX] = {0, 0, 0, 0};
    if (track >= track_count)
        return DK_E_RANGE;
    if (!g)
        return DK_E_NOT_FOUND;
    if (param >= g->declared.param_count)
        return DK_E_RANGE;
    values[param] = value;
    return set_values(track, on, g, values, 1u << param, seen_revision, result);
}

int32_t track_settings_set_on(uint32_t track, uint32_t on, uint32_t seen_revision,
                              track_set_result *result)
{
    if (track >= track_count)
        return DK_E_RANGE;
    uint8_t old[TRACK_VALUE_MAX];
    const uint32_t old_len = load(track, old);
    if (!old_len)
        return DK_E_NOT_FOUND;
    if (track_value_on(old) == (on ? 1u : 0u)) {
        *result = TRACK_SET_SAME;
        return DK_OK;
    }
    uint8_t out[TRACK_VALUE_MAX];
    uint32_t n = track_value_with_on(old, old_len, on, out);
    return write(track, out, n, seen_revision, result);
}
