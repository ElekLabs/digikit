/* module_settings.h: SETTINGS... of a loaded module. Hand-written. */
#ifndef MODULE_SETTINGS_H
#define MODULE_SETTINGS_H
#include <stdint.h>
#include "dkrt.h"

/* The loaded module of a store row that has a menu function: its dkrt_module index, or -1. */
int settings_module(int row, DkrtModule *mod);
void open_settings(int row);
/* Releases the pages the user left. */
void settings_release(void);

#endif
