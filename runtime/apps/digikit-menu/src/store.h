/* store.h: the menu's one owner of the scan, the boot state and the fit. Hand-written. */
#ifndef STORE_H
#define STORE_H
#include <stdint.h>
#include "dkrt.h"
#include "dkm_apply.h"
#include "text_builder.h"

#define MAX_ENT DKRT_SCAN_MAX

/* Read by the proofs. 0 = not read, 1 = ok, 2 = no store, 3 = read error, 4 = bad store, 5 = busy (read it again) */
extern uint32_t STORE;
extern uint32_t NENT;
/* 1 when the file's header says this runtime or device cannot load it. */
extern uint8_t NOK[MAX_ENT];

/* The boot's state, as read by the last read_boot. */
const DkrtBootInfo *store_boot(void);
void read_boot(void);
/* Row i of the last scan, the fit of the last fit_into and the row's boot index (-1: none). */
const DkrtScan *store_row(int i);
const DkrtFitOut *store_fit(void);
int store_boot_index(int i);
/* The name the menu shows for row i and its length: the name of the module's header (DkrtScan.name), else the file name without the folder and the .dkm. It points into the row, which a scan changes. */
const uint8_t *store_name(int i, int *len);
/* The same name of the module at store path `path` for a dialog's title: upper case, both ends kept in `max` characters. */
void store_title_name(const uint8_t *path, int max, txt *t);
/* Scans the store; the pending selection starts again from the saved one. */
void scan_store(void);
/* The runtime judges which of the rows fit next to the `ticked` ones; refit takes the selection's ticks. */
void fit_into(const uint8_t *ticked);
void refit(void);
int wont(int i);
/* What the selection says of module i. */
uint32_t entry_state(int i, dkm_entry *e);
/* YES on a row: ticks or unticks it, or says why it cannot. */
void set_tick(int row);
/* Whether the rows of the last scan may not be every module of the card: the store's list came back full, or a read error ended it. 0 with no store or a bad one (see STORE). */
int store_partial(void);
/* The store path of row i, for dkm_apply_plan. */
const uint8_t *path_of(void *ctx, uint32_t i);
/* Writes the saved selection with the edits applied. */
int32_t write_selection(void);

#endif
