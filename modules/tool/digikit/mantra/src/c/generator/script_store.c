/* script_store: see script_store.h. */
#include "script_store.h"

static saved_script *kept[SCRIPT_STORE_MAX];
static uint32_t count;

static const char *name_of(uint32_t i)
{
    return saved_script_generator(kept[i])->name;
}

/* The place of `name`, or where it goes. */
static uint32_t place_of(const char *name)
{
    uint32_t i = 0;
    while (i < count && script_name_order(name_of(i), name) < 0)
        ++i;
    return i;
}

static int is_at(uint32_t i, const char *name)
{
    return i < count && script_name_order(name_of(i), name) == 0;
}

uint32_t script_store_count(void)
{
    return count;
}

const dk_generator_info *script_store_at(uint32_t index)
{
    return index < count ? saved_script_generator(kept[index]) : 0;
}

uint32_t script_store_content(const dk_generator_info *g)
{
    for (uint32_t i = 0; i < count; ++i) {
        if (saved_script_generator(kept[i]) == g)
            return saved_script_content(kept[i]);
    }
    return 0;
}

void script_store_keep(saved_script *s)
{
    const char *name = saved_script_generator(s)->name;
    const uint32_t at = place_of(name);
    if (is_at(at, name)) {
        saved_script_free(kept[at]);
    } else if (count == SCRIPT_STORE_MAX) {
        saved_script_free(s);
        return;
    } else {
        for (uint32_t i = count; i > at; --i)
            kept[i] = kept[i - 1u];
        ++count;
    }
    kept[at] = s;
}

void script_store_drop(const char *name)
{
    const uint32_t at = place_of(name);
    if (!is_at(at, name))
        return;
    saved_script_free(kept[at]);
    --count;
    for (uint32_t i = at; i < count; ++i)
        kept[i] = kept[i + 1u];
}

void script_store_clear(void)
{
    while (count)
        saved_script_free(kept[--count]);
}
