/* mantra_page: the device page of digikit/mantra, opened by its shortcut: the knob page of the selected track. A is ON (a switch: turn right to switch on, left to switch off), B the generator, C and D its first two parameters (the third and fourth are on a second page, in A and B, nothing repeated; LEFT and RIGHT move
 * between the pages), and below them one row of the 16 steps the trig keys show: the steps that play, and the one playing now. PAGE is not used by the page: the firmware changes the pattern page. YES is not used (the ON cell does it), NO closes the page. Turns write the track's setting as the Workbench page does. This is the one file that knows the
 * input event, the view descriptor and the key names. */
#ifndef MANTRA_PAGE_H
#define MANTRA_PAGE_H
#include <dk/core/module.h>
#include <dk/platform/ui.h>

/* The page opens through `ui`. */
void mantra_page_init(dk_ui *ui);

/* The shortcut action (`shortcuts_action_fn`): open the page, or close it when it is open. */
void mantra_page_open(void *arg, uint32_t index);

#endif
