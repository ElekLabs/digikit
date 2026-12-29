/* project_screen: what the project screen shows (DIGIKIT > Project Manager): the current project and its save state. It only draws; project_view.h fills the view. */
#ifndef PROJECT_SCREEN_H
#define PROJECT_SCREEN_H
#include <dk/platform/canvas.h>

/* What the screen shows, texts included. The caller sets every field on every draw (project_fill.h). */
typedef struct project_screen {
    const char *
        none; /* the line of a device with no current project, or 0; when set, the fields below are not read */
    const char *slot;  /* the project's number */
    const char *name;  /* its name */
    const char *state; /* its save state */
    const char *data;  /* the line for a project with no digikit data, or "" */
} project_screen;

void project_screen_draw(const dk_canvas *canvas, const project_screen *screen);

#endif
