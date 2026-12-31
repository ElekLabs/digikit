/* script_store: the saved scripts that mantra keeps, sorted by name. UI task. */
#ifndef SCRIPT_STORE_H
#define SCRIPT_STORE_H
#include <stdint.h>

#include "saved_script.h"

#define SCRIPT_STORE_MAX 8u

uint32_t script_store_count(void);
const dk_generator_info *script_store_at(uint32_t index); /* 0 past the end */
/* The content number of a kept script's generator, else 0. */
uint32_t script_store_content(const dk_generator_info *g);

/* Takes `s`, checked, in place of the script of its name. When full, frees `s`. */
void script_store_keep(saved_script *s);
void script_store_drop(const char *name);
void script_store_clear(void);

#endif
