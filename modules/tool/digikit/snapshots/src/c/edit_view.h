/* edit_view: the running EDIT on the device: its keys YES and NO (a key mode of the shortcuts service), its line over the firmware's page and its passes. */
#ifndef DK_SNAPSHOTS_EDIT_VIEW_H
#define DK_SNAPSHOTS_EDIT_VIEW_H
#include "calls.h"

void edit_view_init(const snapshots_calls *calls);
/* Begins the EDIT of `slot`: 0, or why not (edit_begin, or DK_E_BUSY when another module's mode holds the keys). */
int32_t edit_view_begin(uint8_t slot);
int edit_view_on(void);
/* A snapshot's key came: it does nothing during EDIT, and the YES that is held does not save. */
void edit_view_chord(void);
/* At unload: the way back in the project stays. */
void edit_view_fini(void);

#endif
