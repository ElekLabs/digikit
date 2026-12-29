/* shortcuts_screen: the page drawn: the title bar (SHORTCUTS, or SHORTCUTS > MODULE), the rows of the list as column rows (a module: its name, a mark, its number of actions; an action:
 * its label, a mark, its keys) in the compact list's selection rows with the scroll bar at the right, and the bottom line in the hint strip's place. The stock confirm of a stock
 * combination is not drawn here (the device's dialog). The view and the stories fill the struct (shortcuts_fill.h). */
#ifndef SHORTCUTS_SCREEN_H
#define SHORTCUTS_SCREEN_H
#include <dk/ui/ui.h>

/* A row as the screen draws it: a module (its number of actions in `keys`), an action or a place to save to. */
typedef struct shortcuts_screen_row {
    char mark; /* a dk_column_mark, shown before the keys; 0 for none */
    char name[40];
    char keys[24];
} shortcuts_screen_row;

/* What the screen shows. */
typedef struct shortcuts_screen {
    const char *title, *note;
    uint32_t count;         /* the rows of the list; 0 shows NO ACTIONS */
    uint32_t cursor;        /* the selected row */
    dk_scroll_text *scroll; /* the scroll of the selected row's label, kept between draws */
    void *arg;              /* given to both functions */
    /* The first row to draw when the box holds `shown` rows: the list learns the number here. */
    uint32_t (*window)(void *arg, uint32_t shown);
    void (*row)(void *arg, uint32_t index, shortcuts_screen_row *out);
} shortcuts_screen;

/* Draws `s` in `c`, the whole screen. */
void shortcuts_screen_draw(const dk_canvas *c, const shortcuts_screen *s);

#endif
