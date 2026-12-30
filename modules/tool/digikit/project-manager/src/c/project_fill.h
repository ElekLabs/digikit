/* project_fill: the project screen's view struct from the facts of the current project. The view (project_view.c) and the stories call it, so both show the same texts. */
#ifndef PROJECT_FILL_H
#define PROJECT_FILL_H
#include <stdint.h>

#include "project_screen.h"
#include "project_text.h"

/* Sets the fields of `screen`. `title` holds the texts of the number and the name, so it lives as long as `screen`. `slot` and `name` are read only when `have` is not 0. */
static inline void project_fill(project_screen *screen, char title[PROJECT_LINE_MAX], int have,
                                uint32_t slot, const uint8_t name[PROJECT_NAME_BYTES],
                                uint32_t status)
{
    screen->none = have ? 0 : project_text_none();
    if (!have)
        return;
    /* "NNN NAME": the number and the name are two rows */
    project_text_title(title, slot, name);
    screen->name = title[3] ? title + 4 : "";
    title[3] = 0;
    screen->slot = title;
    screen->state = project_text_state(status);
    screen->data = project_text_data(status);
}

#endif
