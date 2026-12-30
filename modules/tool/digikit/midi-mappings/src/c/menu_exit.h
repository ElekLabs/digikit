/* menu_exit: closes the menus over the parameter page, so that the user is back on that page. The firmware has no call for this, so it taps SETTINGS, which closes the
 * SETTINGS menu and the views that it holds. FUNC + SETTINGS saves the project: with FUNC down it does nothing, and the menus stay. The caller uses it only from a view
 * that was opened from the SETTINGS menu, so the menu is there to close. It taps once and does not try again. */
#ifndef MIDI_MENU_EXIT_H
#define MIDI_MENU_EXIT_H
#include <dk/platform/input.h>
#include <dk/platform/input_event.h>

typedef struct menu_exit {
    dk_input *input; /* 0 without core/input: the menus stay */
    uint32_t device;
    uint8_t func; /* FUNC is down, as the events of the view say */
} menu_exit;

void menu_exit_init(menu_exit *m, dk_input *input, uint32_t device);
/* A new view: FUNC is up until an event says different. */
void menu_exit_reset(menu_exit *m);
/* Every event of the view. 1 when the view must take it: it takes the press of FUNC, so that it also gets the release. */
int menu_exit_see(menu_exit *m, const dk_input_event *e);
/* Taps SETTINGS, unless FUNC is down. */
void menu_exit_run(const menu_exit *m);

#endif
