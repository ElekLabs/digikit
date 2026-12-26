/* project_view: the open project screen: it opens the view and reads the project service for each frame. */
#ifndef PROJECT_VIEW_H
#define PROJECT_VIEW_H
#include <dk/platform/ui.h>

/* Keeps the UI handle (it must outlive the module). */
void project_view_init(dk_ui *ui);

/* Opens the screen (the SETTINGS row's `open`). */
void project_view_open(void *arg);

#endif
