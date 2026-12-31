/* learn_view: LEARN on the device's screen. LEARN itself is the service's; this starts and stops it and owns the overlay that shows its step over the page of the
 * firmware: an overlay takes no key, so the panel operates as usual. The overlay closes itself when LEARN ends. */
#ifndef MIDI_LEARN_VIEW_H
#define MIDI_LEARN_VIEW_H
#include <dk/platform/parameters.h>
#include <dk/platform/ui.h>

/* The handle of the views, and the device whose panel may light NO. */
void learn_view_init(dk_ui *ui, uint32_t device);
/* Starts LEARN and shows its header; safe while it is on. 0 or the status of the service. When the header cannot open, LEARN ends again: DK_E_BUSY. */
int32_t learn_view_start(void);
/* The same for the action `id`; the header names it `label` for a moment before it asks for the control. */
int32_t learn_view_start_action(dk_param_id id, const char *label);
/* Stops LEARN; the header goes at its next tick. 0 or the status of the service. */
int32_t learn_view_stop(void);
/* 1 while LEARN is on and its header is up. */
int learn_view_is_on(void);

#endif
