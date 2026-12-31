/* shipped_scripts: the compiled scripts that mantra ships (scripts/), in name order.
 * packages/script-lang/scripts/generate.ts writes shipped_scripts.c. */
#ifndef SHIPPED_SCRIPTS_H
#define SHIPPED_SCRIPTS_H
#include <stdint.h>

/* The most that script_store has room for. */
#define SHIPPED_SCRIPTS_MAX 4u

typedef struct shipped_script {
    const char *name;
    const uint8_t *bytes;
    uint32_t len;
} shipped_script;

extern const shipped_script shipped_scripts[];
extern const uint32_t shipped_scripts_count;

#endif
