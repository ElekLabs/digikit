/* module_names.h: the texts of a module's names and store path. Hand-written. */
#ifndef MODULE_NAMES_H
#define MODULE_NAMES_H
#include <stdint.h>
#include "text_builder.h"

#define BOOT_NAME_LEN 28 /* bytes of dkrt_boot_name's output */

/* The file name of a path, upper case, at most max characters: from the end, or with head the first ones. */
void name_of(const uint8_t *p, int len, int max, int head, txt *t);
int path_len(const uint8_t *p, int max);
/* The length of a path without its .dkm. */
int stem_len(const uint8_t *p);
/* The name `name` of `len` bytes, upper case. Short titles keep both ends of it. */
void short_name(const uint8_t *name, int len, int max, txt *t);
/* Is the file name `name` (a boot name: the leaf of a store path, 27 characters at most, NUL padded) the leaf of the path p? */
int leaf_is(const uint8_t *p, const uint8_t *name);
int same_text(const uint8_t *a, const uint8_t *b, int max);

#endif
