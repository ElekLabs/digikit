/* mantra_script: one checked script, shipped with mantra or saved on the card: its name, bytes
 * and declaration. */
#ifndef MANTRA_SCRIPT_H
#define MANTRA_SCRIPT_H
#include "script_name.h"
#include "script_vm.h"

/* The longest file: the compiler's limit (packages/script-lang/decl/isa.toml). */
#define SCRIPT_FILE_BYTES_MAX 1024u

typedef struct mantra_script {
    char name[SCRIPT_NAME_MAX + 1u];
    const uint8_t *bytes;
    uint32_t len;
    uint32_t script_hash; /* of the bytes */
    script_vm_description declared;
} mantra_script;

/* Checks `len` bytes and makes the script `name` of them. The bytes stay where they are.
 * Returns 0, or the interpreter's negative code. */
int32_t mantra_script_check(mantra_script *s, const char *name, const uint8_t *bytes, uint32_t len);

/* A block of the module arena for a script and a file of `size` bytes, or 0 when full. */
mantra_script *mantra_script_alloc(uint32_t size);
void mantra_script_free(mantra_script *s);
/* Where the file goes in that block. */
uint8_t *mantra_script_file(mantra_script *s);

/* The largest value of a param; GENERATOR_MAX_STEPS for one that ends at the track's length. */
int32_t mantra_script_param_max(const script_vm_param *p);
/* `value` kept in the range of param `index`. A choice goes from 0 to its last index. */
int32_t mantra_script_param_clamp(const mantra_script *s, uint32_t index, int32_t value);
/* The hash of the name of param `index`, which stored settings use. */
uint32_t mantra_script_param_hash(const mantra_script *s, uint32_t index);
/* The index of the param called `name`, or SCRIPT_PARAMS_MAX. */
uint32_t mantra_script_param_index(const mantra_script *s, const char *name);
/* The name of choice `index`, below `p->choice_count`. */
const char *mantra_script_param_choice(const script_vm_param *p, uint32_t index);

/* The label of a script or a param: `name` with a capital first letter, cut to `size` - 1. */
void mantra_script_label(const char *name, char *out, uint32_t size);

#endif
