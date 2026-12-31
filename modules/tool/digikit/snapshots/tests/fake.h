/* A runtime of a few knobs: the values by (item, track), the settings by key, and the kit. */
#ifndef DK_SNAPSHOTS_FAKE_H
#define DK_SNAPSHOTS_FAKE_H
#include <string.h>

#include <dk/core/status.h>

#include "../src/c/calls.h"

#define ITEMS 64

static struct {
    int16_t values[ITEMS][16];
    int gone[ITEMS]; /* knobs that are not there */
    int busy[ITEMS]; /* knobs whose service is busy */
    uint32_t kit;
    struct {
        char key[8];
        uint8_t bytes[1024];
        uint32_t len;
    } settings[20];
    int32_t refuse; /* what a save answers */
    int sets;
} fake;

static int32_t fake_get(dk_param_id id, uint32_t track, int32_t *value)
{
    if (fake.busy[id.item])
        return DK_E_BUSY;
    if (fake.gone[id.item])
        return DK_E_NOT_FOUND;
    *value = fake.values[id.item][track];
    return 0;
}

static int32_t fake_set(dk_param_id id, uint32_t track, int32_t value)
{
    fake.values[id.item][track] = (int16_t)value;
    fake.sets++;
    return 0;
}

static uint32_t fake_kit(void)
{
    return fake.kit;
}

static int find(const char *key)
{
    for (int i = 0; i < 20; i++)
        if (!strcmp(fake.settings[i].key, key))
            return i;
    return -1;
}

static int32_t fake_load(const char *key, void *out, uint32_t cap)
{
    const int at = find(key);
    if (at < 0)
        return DK_E_SET_NOKEY;
    if (fake.settings[at].len > cap)
        return DK_E_SET_VALUE;
    memcpy(out, fake.settings[at].bytes, fake.settings[at].len);
    return (int32_t)fake.settings[at].len;
}

static int32_t fake_save(const char *key, const void *value, uint32_t len)
{
    if (fake.refuse)
        return fake.refuse;
    int at = find(key);
    if (at < 0)
        at = find("");
    strcpy(fake.settings[at].key, key);
    memcpy(fake.settings[at].bytes, value, len);
    fake.settings[at].len = len;
    return 0;
}

static int32_t fake_remove(const char *key)
{
    const int at = find(key);
    if (at < 0)
        return DK_E_SET_NOKEY;
    if (fake.refuse)
        return fake.refuse;
    memset(&fake.settings[at], 0, sizeof fake.settings[at]);
    return 0;
}

static const snapshots_calls fake_calls = {fake_get,  fake_set,  fake_kit,
                                           fake_load, fake_save, fake_remove};

static void fake_reset(void)
{
    memset(&fake, 0, sizeof fake);
    fake.kit = 100;
}

#endif
