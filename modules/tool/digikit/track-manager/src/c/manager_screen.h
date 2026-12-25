/* manager_screen: what the track manager shows: the stock track grid, the cursor's track as the lit cell, a mark on each named track, and the cursor's number and
 * name under the title. It only draws; manager_view.h fills the view. */
#ifndef MANAGER_SCREEN_H
#define MANAGER_SCREEN_H
#include <stdint.h>
#include <dk/platform/canvas.h>

/* What the screen shows, texts included. Plain data: the caller fills it on every draw (manager_fill.h). */
typedef struct manager_screen {
    uint32_t count;   /* the tracks; 16 at most are drawn */
    uint32_t cursor;  /* the selected track, from 0 */
    uint32_t named;   /* bit t: track t has a name */
    const char *line; /* the selected track's number and name */
} manager_screen;

void manager_screen_draw(const dk_canvas *canvas, const manager_screen *screen);

#endif
