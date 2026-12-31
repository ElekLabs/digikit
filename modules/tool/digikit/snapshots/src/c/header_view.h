/* header_view: the one header line of the module over the firmware's page, and its timer. It shows a note for a second, or the line of a source for as long as the
   source has one. A note covers the source's line while it lasts. It opens at the next pass of its timer, over the views that a key
   press leaves then. */
#ifndef DK_SNAPSHOTS_HEADER_VIEW_H
#define DK_SNAPSHOTS_HEADER_VIEW_H
#include <dk/platform/ui.h>

#include "header_screen.h"

#define HEADER_TICK_MS 50

/* One pass of the source: fills `out`; 0 when it has no line any more. */
typedef int (*header_source)(header_line *out);

void header_view_init(dk_ui *ui);
/* Shows `line` for a second. */
void header_view_note(const header_line *line);
/* Shows the line of `source` from now until it has none. */
void header_view_follow(header_source source);
/* Stops the timer, at unload. */
void header_view_fini(void);

#endif
