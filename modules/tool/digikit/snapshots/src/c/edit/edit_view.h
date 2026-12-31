/* edit_view: the EDIT on the device: the session of edit_session.h with its keys as a key mode of the shortcuts service and its line over the firmware's page. */
#ifndef DK_SNAPSHOTS_EDIT_VIEW_H
#define DK_SNAPSHOTS_EDIT_VIEW_H
#include "edit_session.h"

void edit_view_init(const snapshots_calls *calls);
/* As `edit_session_begin`, with the line shown from now. */
int32_t edit_view_begin(uint8_t slot);
edit_session *edit_view_session(void);
/* At unload. */
void edit_view_fini(void);

#endif
