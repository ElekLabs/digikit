/* project_screen: what the project screen shows (SETTINGS > PROJECT): the current project and its save state. It only draws; project_view.h fills the view. */
#ifndef PROJECT_SCREEN_H
#define PROJECT_SCREEN_H
#include <stdint.h>
#include <dk/platform/canvas.h>

#include "project_text.h"

/* What the screen shows. Plain data: the caller fills it on every draw. */
typedef struct project_screen {
    int have;      /* 0: there is no current project, and the fields below are not read */
    uint32_t slot; /* from 0 */
    uint8_t name[PROJECT_NAME_BYTES]; /* the firmware's name field */
    uint32_t status;                  /* the PROJECT_STATUS_* bits */
} project_screen;

void project_screen_draw(const dk_canvas *canvas, const project_screen *screen);

#endif
