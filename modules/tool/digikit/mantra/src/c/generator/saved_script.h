/* saved_script: one script of the card in a block of the module arena: its bytes and its
 * declaration. */
#ifndef SAVED_SCRIPT_H
#define SAVED_SCRIPT_H
#include <stdint.h>

#include "generator.h"
#include "script_name.h"

/* The longest file: the compiler's limit (packages/script-lang/decl/isa.toml). */
#define SAVED_SCRIPT_BYTES_MAX 1024u

typedef struct saved_script saved_script;

/* A block for a file of `size` bytes, or 0 when the arena is full. */
saved_script *saved_script_alloc(uint32_t size);
void saved_script_free(saved_script *s);
/* Where the file goes. */
uint8_t *saved_script_bytes(saved_script *s);

/* Checks the `len` bytes of the block and makes the generator `name` from them.
 * Returns 0, the interpreter's negative code, or SAVED_SCRIPT_E_PREVIOUS. */
int32_t saved_script_check(saved_script *s, const char *name, uint32_t len);
/* The script reads `ctx.previous`, which mantra does not keep. */
#define SAVED_SCRIPT_E_PREVIOUS (-100)

/* Valid after a check that returned 0. */
const dk_generator_info *saved_script_generator(const saved_script *s);
/* A hash of the bytes. */
uint32_t saved_script_content(const saved_script *s);

#endif
