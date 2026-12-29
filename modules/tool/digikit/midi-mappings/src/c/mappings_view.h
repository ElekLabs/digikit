/* mappings_view: the page as a full-screen view of the module: DIGIKIT > MIDI Mappings opens it. It joins the page (mapping_page.h) to the view and to the calls of the
 * midi service: keys go to the page, the tick takes in what changed outside and mapping_fill draws. One view at a time. */
#ifndef MIDI_MAPPINGS_VIEW_H
#define MIDI_MAPPINGS_VIEW_H
#include <dk/platform/input.h>
#include <dk/platform/ui.h>

/* The handle of the views, and the handle that presses keys (0 without core/input). */
void mappings_view_init(dk_ui *ui, dk_input *input, uint32_t device);
/* The menu row: opens the page; nothing when it is open. */
void mappings_view_open(void *arg);

#endif
