/* The package part of the UI components as one translation unit. The sources below each include the canvas headers, whose functions (`dk_sub_clip`, `dk_sub_text_in`, `dk_canvas_sub`, ...) are `static inline`:
   compiled one by one, the object holds a copy of each for every source. In one unit it holds each once. The host stories compile the same sources as one unit too (packages/dkstories/build.rs), and
   the host tests link them one by one (runtime/platform/ui/host/build.rs), so a name two sources share fails in the stories. This file is not a source of those builds. */
/* before the first include: the functions of <dk/ui/components/scroll_text.h> are private to this unit, so unused ones take no space in the package */
#define DK_SCROLL_TEXT_API static inline
#include "src/sub_canvas.c"
#include "src/scroll_text.c"
#include "src/param_row.c"
#include "src/param_page.c"
#include "src/browser_list.c"
#include "focus/focus_list.c"
#include "focus/plain_list.c"
#include "src/scrollbar.c"
#include "src/title_bar.c"
#include "src/column_row.c"
#include "src/side_panel.c"
#include "focus/focus_panel.c"
#include "src/scroll_page.c"
#include "focus/focus_scroll_page.c"
#include "focus/chooser_view.c"
#include "src/search_bar.c"
#include "src/page_dots.c"
#include "src/text.c"
#include "src/path.c"
#include "src/row_sort.c"
