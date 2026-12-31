/* opened_screen: draws an opened snapshot from what it is given: the list, the page of an empty place, and the panel of the filter or of the menu. */
#ifndef DK_SNAPSHOTS_OPENED_SCREEN_H
#define DK_SNAPSHOTS_OPENED_SCREEN_H
#include <dk/ui/components/detail_list.h>
#include <dk/ui/components/empty_page.h>
#include <dk/ui/components/side_panel.h>

typedef struct opened_screen {
    const dk_detail_list_view *list; /* 0: the page of an empty place */
    const char *empty_words, *empty_hint;
    const dk_side_panel_view *filter, *menu; /* 0 while closed */
    dk_scroll_text *scroll;                  /* moves a long name */
} opened_screen;

/* The knobs that the list holds; 0 for none. */
uint32_t opened_screen_draw(const dk_canvas *canvas, const opened_screen *screen);

#endif
