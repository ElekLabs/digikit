/* panel_menu: the rows of one side panel and its cursor: the menu of the page, the menu and the track filter of the opened snapshot. It decides what a key does and
   draws nothing. A row is a number that its owner gives a meaning. */
#ifndef DK_SNAPSHOTS_PANEL_MENU_H
#define DK_SNAPSHOTS_PANEL_MENU_H
#include <stdint.h>

#include "../edit/yes_key.h"

#define PANEL_MENU_MAX 17  /* ALL and the 16 tracks */
#define PANEL_MENU_SHOWN 8 /* the rows that a panel holds */

typedef struct panel_menu {
    uint8_t open;
    uint8_t row; /* of the cursor */
    uint8_t count;
    uint8_t item[PANEL_MENU_MAX];
    yes_key yes;
} panel_menu;

void panel_menu_clear(panel_menu *menu);
void panel_menu_add(panel_menu *menu, uint8_t item);
/* Opens it with the cursor on the row of `item`, else on the first. A menu with no row stays closed. */
void panel_menu_open(panel_menu *menu, uint8_t item);
/* A press or release of a key: UP and DOWN move, NO and LEFT close. YES picks the row under the cursor at its release, and not when a snapshot's key (YES +
   TRIG) came while it was held: that key closes the panel. The picked item, else -1. */
int panel_menu_key(panel_menu *menu, uint32_t key, int down);
/* Picks the row under the cursor and closes: its item. */
int panel_menu_pick(panel_menu *menu);
/* The first row to draw. */
uint32_t panel_menu_first(const panel_menu *menu);

#endif
