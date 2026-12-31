/* saved_script: see saved_script.h. */
#include "saved_script.h"

#include <dk/runtime/gen/imports.h>

#include "name_hash.h"
#include "script_vm.h"

#define PARAM_TEXT (GENERATOR_MAX_NAME + 1u)

struct saved_script {
    dk_generator_info info;
    dk_generator_script script;
    dk_generator_param params[GENERATOR_MAX_PARAMS];
    uint32_t content;
    char name[SAVED_SCRIPT_NAME_MAX + 1u];
    char label[SAVED_SCRIPT_NAME_MAX + 1u];
    char param_name[GENERATOR_MAX_PARAMS][PARAM_TEXT];
    char param_label[GENERATOR_MAX_PARAMS][PARAM_TEXT];
    uint8_t bytes[];
};

saved_script *saved_script_alloc(uint32_t size)
{
    return dk_alloc((uint32_t)sizeof(saved_script) + size);
}

void saved_script_free(saved_script *s)
{
    dk_free(s);
}

uint8_t *saved_script_bytes(saved_script *s)
{
    return s->bytes;
}

/* A label is the name with a capital first letter. */
static void set_text(char *name, char *label, const uint8_t *from, uint32_t len)
{
    for (uint32_t i = 0; i < len; ++i) {
        name[i] = (char)from[i];
        label[i] = name[i];
    }
    name[len] = 0;
    label[len] = 0;
    if (label[0] >= 'a' && label[0] <= 'z')
        label[0] = (char)(label[0] - 'a' + 'A');
}

int32_t saved_script_check(saved_script *s, const char *name, uint32_t len)
{
    script_vm_description d;
    const int32_t r = script_vm_describe(s->bytes, len, &d);
    if (r != 0)
        return r;
    if (d.reads_previous)
        return SAVED_SCRIPT_E_PREVIOUS;
    uint32_t name_len = 0;
    while (name[name_len])
        ++name_len;
    set_text(s->name, s->label, (const uint8_t *)name, name_len);
    for (uint32_t i = 0; i < d.param_count; ++i) {
        const script_vm_param *p = &d.params[i];
        const int to_length = p->max == SCRIPT_VM_LENGTH_BOUND;
        set_text(s->param_name[i], s->param_label[i], p->name, p->name_len);
        s->params[i] = (dk_generator_param){
            .name = s->param_name[i],
            .label = s->param_label[i],
            .kind = to_length ? DK_GENERATOR_LENGTH_VALUE : DK_GENERATOR_VALUE,
            .min = p->min,
            .max = to_length ? (int32_t)GENERATOR_MAX_STEPS : p->max,
            .default_value = p->default_value,
        };
    }
    s->script = (dk_generator_script){s->bytes, len, d.reads_trigs};
    s->info = (dk_generator_info){
        .name = s->name,
        .label = s->label,
        .description = "",
        .param_count = d.param_count,
        .params = s->params,
        .script = &s->script,
    };
    uint32_t h = NAME_HASH_START;
    for (uint32_t i = 0; i < len; ++i)
        h = name_hash_mix(h, s->bytes[i]);
    s->content = h;
    return 0;
}

const dk_generator_info *saved_script_generator(const saved_script *s)
{
    return &s->info;
}

uint32_t saved_script_content(const saved_script *s)
{
    return s->content;
}
