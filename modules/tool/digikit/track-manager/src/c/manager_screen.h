/* manager_screen: what the track manager shows: the stock track grid, the cursor's track as the lit cell, a mark on each named track, and the cursor's number and
 * name under the title. It only draws; manager_view.h fills the view. */
#ifndef MANAGER_SCREEN_H
#define MANAGER_SCREEN_H
#include <stdint.h>
#include <dk/platform/canvas.h>

#include "track_names.h"

/* What the screen shows. Plain data: the caller fills it on every draw. */
typedef struct manager_screen {
    const track_names *names; /* the names and the track count; 16 tracks at most are drawn */
    uint32_t cursor;          /* the selected track, from 0 */
} manager_screen;

void manager_screen_draw(const dk_canvas *canvas, const manager_screen *screen);

#endif
