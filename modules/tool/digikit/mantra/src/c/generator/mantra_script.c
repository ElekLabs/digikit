/* mantra_script: see mantra_script.h. */
#include "mantra_script.h"

#include <dk/runtime/gen/imports.h>

#include "name_hash.h"

int32_t mantra_script_check(mantra_script *s, const char *name, const uint8_t *bytes, uint32_t len)
{
    const int32_t r = script_vm_describe(bytes, len, &s->declared);
    if (r != 0)
        return r;
    uint32_t n = 0;
    for (; name[n] && n < SCRIPT_NAME_MAX; ++n)
        s->name[n] = name[n];
    s->name[n] = 0;
    s->bytes = bytes;
    s->len = len;
    uint32_t h = NAME_HASH_START;
    for (uint32_t i = 0; i < len; ++i)
        h = name_hash_mix(h, bytes[i]);
    s->script_hash = h;
    return 0;
}

mantra_script *mantra_script_alloc(uint32_t size)
{
    return dk_alloc((uint32_t)sizeof(mantra_script) + size);
}

void mantra_script_free(mantra_script *s)
{
    dk_free(s);
}

uint8_t *mantra_script_file(mantra_script *s)
{
    return (uint8_t *)(s + 1);
}

int32_t mantra_script_param_max(const script_vm_param *p)
{
    return p->max == SCRIPT_VM_LENGTH_BOUND ? (int32_t)GENERATOR_MAX_STEPS : p->max;
}

int32_t mantra_script_param_clamp(const mantra_script *s, uint32_t index, int32_t value)
{
    const script_vm_param *p = &s->declared.params[index];
    const int32_t max = mantra_script_param_max(p);
    return value < p->min ? p->min : (value > max ? max : value);
}

uint32_t mantra_script_param_hash(const mantra_script *s, uint32_t index)
{
    return name_hash(s->declared.params[index].name);
}

uint32_t mantra_script_param_index(const mantra_script *s, const char *name)
{
    const uint32_t hash = name_hash(name);
    for (uint32_t i = 0; i < s->declared.param_count; ++i) {
        if (mantra_script_param_hash(s, i) == hash)
            return i;
    }
    return SCRIPT_PARAMS_MAX;
}

const char *mantra_script_param_choice(const script_vm_param *p, uint32_t index)
{
    const char *at = p->choices;
    for (uint32_t i = 0; i < index; ++i) {
        while (*at++) {
        }
    }
    return at;
}

void mantra_script_label(const char *name, char *out, uint32_t size)
{
    uint32_t n = 0;
    for (; name[n] && n + 1u < size; ++n)
        out[n] = name[n];
    out[n] = 0;
    if (out[0] >= 'a' && out[0] <= 'z')
        out[0] = (char)(out[0] - 'a' + 'A');
}
