/* tbl_list.h: the TBL list of WAVE (src/tbl_list.c): the stock SAMP flow (Digitakt II manual 9.7) over the eight table pairs. */
#ifndef WAVE_TBL_LIST_H
#define WAVE_TBL_LIST_H
#include <stdint.h>

/* Opens the list for `track` from the click on TBL: dk_param_set works for as long as the list holds the keys. */
void tbl_list_open(uint32_t track);
/* Closes the list; call in fini. */
void tbl_list_fini(void);
#endif
