/* A fake byte store behind dk_settings_get and dk_settings_put, for the host drivers of digikit/mantra: 32 keys, a value of up to 1024 bytes (the runtime's limit) and a count of the
 * writes. Included once by a driver. */
#ifndef FAKE_SETTINGS_H
#define FAKE_SETTINGS_H
#undef NDEBUG
#include <assert.h>
#include <stdint.h>
#include <string.h>

#include <dk/core/module.h>
#include <dk/platform/settings.h>

struct dk_settings {
    struct {
        char key[16];
        uint8_t bytes[1024];
        uint32_t len;
        int used;
    } entries[32];
    uint32_t puts;
};
static dk_settings fake_settings;
/* Runs once after the next dk_settings_get has answered (0: none): a second writer that changes the store between two reads. */
static void (*fake_settings_after_get)(void);
/* What dk_settings_put answers: 0 to store, or an error (the value is then not stored and not counted). */
static int32_t fake_settings_put_result;

static inline void fake_settings_reset(void)
{
    memset(&fake_settings, 0, sizeof fake_settings);
    fake_settings_put_result = 0;
}

int32_t dk_settings_open(dk_module_ctx *ctx, dk_settings **out)
{
    (void)ctx;
    *out = &fake_settings;
    return 0;
}
static int32_t fake_settings_get(dk_settings *s, const char *key, void *out, uint32_t cap)
{
    for (unsigned i = 0; i < 32; ++i) {
        if (s->entries[i].used && strcmp(s->entries[i].key, key) == 0) {
            if (cap < s->entries[i].len)
                return DK_E_SET_VALUE;
            memcpy(out, s->entries[i].bytes, s->entries[i].len);
            return (int32_t)s->entries[i].len;
        }
    }
    return DK_E_SET_NOKEY;
}
int32_t dk_settings_get(dk_settings *s, const char *key, void *out, uint32_t cap)
{
    const int32_t r = fake_settings_get(s, key, out, cap);
    void (*after)(void) = fake_settings_after_get;
    fake_settings_after_get = 0;
    if (after)
        after();
    return r;
}
int32_t dk_settings_put(dk_settings *s, const char *key, const void *value, uint32_t len)
{
    assert(len <= 1024 && strlen(key) < 16);
    if (fake_settings_put_result)
        return fake_settings_put_result;
    unsigned at = 0;
    while (at < 32 && s->entries[at].used && strcmp(s->entries[at].key, key) != 0)
        ++at;
    assert(at < 32);
    strcpy(s->entries[at].key, key);
    memcpy(s->entries[at].bytes, value, len);
    s->entries[at].len = len;
    s->entries[at].used = 1;
    ++s->puts;
    return 0;
}

/* Puts `bytes` under `key` as an older boot, a newer module or the project overlay would have left them, without counting a write. */
static inline void fake_settings_plant(const char *key, const void *bytes, uint32_t len)
{
    uint32_t before = fake_settings.puts;
    assert(dk_settings_put(&fake_settings, key, bytes, len) == 0);
    fake_settings.puts = before;
}

/* The bytes now under `key`: their length, or -1 for none. */
static inline int32_t fake_settings_bytes(const char *key, uint8_t out[1024])
{
    int32_t n = dk_settings_get(&fake_settings, key, out, 1024);
    return n < 0 ? -1 : n;
}

#endif
