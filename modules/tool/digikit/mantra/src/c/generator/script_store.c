/* script_store: see script_store.h. */
#include "script_store.h"

#include <dk/core/log.h>

#include "name_hash.h"
#include "shipped_scripts.h"

static mantra_script shipped[SHIPPED_SCRIPTS_COUNT];
static uint32_t shipped_count;
static mantra_script *saved[SCRIPT_STORE_MAX];
static uint32_t saved_count;

/* The place of the saved script `name`, or where it goes. */
static uint32_t place_of(const char *name)
{
    uint32_t i = 0;
    while (i < saved_count && script_name_order(saved[i]->name, name) < 0)
        ++i;
    return i;
}

static int is_at(uint32_t i, const char *name)
{
    return i < saved_count && script_name_order(saved[i]->name, name) == 0;
}

void script_store_init(void)
{
    script_store_clear();
    shipped_count = 0;
    for (uint32_t i = 0; i < SHIPPED_SCRIPTS_COUNT; ++i) {
        const shipped_script *from = &shipped_scripts[i];
        const int32_t r =
            mantra_script_check(&shipped[shipped_count], from->name, from->bytes, from->len);
        if (r == 0)
            ++shipped_count;
        else
            dk_log(DK_LOG_WARN, "mantra script refused", (uint32_t)r);
    }
}

uint32_t script_store_count(void)
{
    return shipped_count + saved_count;
}

const mantra_script *script_store_at(uint32_t index)
{
    if (index < shipped_count)
        return &shipped[index];
    return index < script_store_count() ? saved[index - shipped_count] : 0;
}

const mantra_script *script_store_find_name(const char *name)
{
    for (uint32_t i = 0; i < script_store_count(); ++i) {
        if (script_name_order(script_store_at(i)->name, name) == 0)
            return script_store_at(i);
    }
    return 0;
}

const mantra_script *script_store_find_name_hash(uint32_t hash)
{
    for (uint32_t i = 0; i < script_store_count(); ++i) {
        if (name_hash(script_store_at(i)->name) == hash)
            return script_store_at(i);
    }
    return 0;
}

uint32_t script_store_hash(void)
{
    uint32_t h = NAME_HASH_START;
    for (uint32_t i = 0; i < script_store_count(); ++i) {
        h = name_hash_mix_word(h, name_hash(script_store_at(i)->name));
        h = name_hash_mix_word(h, script_store_at(i)->script_hash);
    }
    return h;
}

int script_store_is_shipped(const char *name)
{
    for (uint32_t i = 0; i < shipped_count; ++i) {
        if (script_name_clashes(shipped[i].name, name))
            return 1;
    }
    return 0;
}

void script_store_keep(mantra_script *s)
{
    const uint32_t at = place_of(s->name);
    if (is_at(at, s->name)) {
        mantra_script_free(saved[at]);
    } else if (saved_count == SCRIPT_STORE_MAX) {
        mantra_script_free(s);
        return;
    } else {
        for (uint32_t i = saved_count; i > at; --i)
            saved[i] = saved[i - 1u];
        ++saved_count;
    }
    saved[at] = s;
}

void script_store_drop(const char *name)
{
    const uint32_t at = place_of(name);
    if (!is_at(at, name))
        return;
    mantra_script_free(saved[at]);
    --saved_count;
    for (uint32_t i = at; i < saved_count; ++i)
        saved[i] = saved[i + 1u];
}

void script_store_clear(void)
{
    while (saved_count)
        mantra_script_free(saved[--saved_count]);
}
