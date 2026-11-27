/* samp_list.h: the SAMP list of XFADE (src/samp_list.c), the stock SAMP flow (Digitakt II manual 9.7) over the module's 16-slot pool. */
#ifndef XFADE_SAMP_LIST_H
#define XFADE_SAMP_LIST_H
#include <stdint.h>
#include <dk/sample/pool.h>
#include <dk/platform/ui.h>

/* Call in init with the pool and the UI handle (ui may be 0: the list then never opens). */
void samp_list_init(dk_sample_pool *pool, dk_ui *ui);
/* Opens the list for `track` from the click on SAMP: dk_param_set works for as long as the list holds the keys. */
void samp_list_open(uint32_t track);
/* Closes the list; call in fini. */
void samp_list_fini(void);
#endif
