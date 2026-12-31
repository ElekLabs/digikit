/* script_store: the scripts that a track can play: the shipped ones first, then the saved ones,
 * each part in name order. UI task.
 * The reader frees saved scripts in the module's tick: do not keep a pointer after the call,
 * keep its `content`. */
#ifndef SCRIPT_STORE_H
#define SCRIPT_STORE_H
#include <stdint.h>

#include "mantra_script.h"

/* The most saved scripts. */
#define SCRIPT_STORE_MAX 8u

/* Checks the shipped scripts, and drops the saved ones. */
void script_store_init(void);

uint32_t script_store_count(void);
const mantra_script *script_store_at(uint32_t index); /* 0 past the end */

/* The script with this `content`, or 0. */
const mantra_script *script_store_find_content(uint32_t content);
/* The script called `name`, or 0. */
const mantra_script *script_store_find_name(const char *name);
/* The script whose name has the `name_hash` `hash`, or 0. */
const mantra_script *script_store_find_hash(uint32_t hash);

/* 1 when a shipped script has the name, in any letter case. */
int script_store_is_shipped(const char *name);

/* Takes `s`, checked, in place of the saved script of its name. When full, frees `s`. */
void script_store_keep(mantra_script *s);
/* Removes the saved script of this name. */
void script_store_drop(const char *name);
/* Removes all saved scripts. */
void script_store_clear(void);

#endif
