/* The wrap rule of a text that is drawn row by row. One source (page_row.c) for the menu's screens, in the system package, and for the text page that a module
   links (scroll_page.c). */
#ifndef DK_SDK_UI_PAGE_ROW_H
#define DK_SDK_UI_PAGE_ROW_H
#include <dk/platform/canvas.h>
#include <stdint.h>

/** The next row of the line `text` from `*pos`, wrapped to `room` columns: its length. A line breaks at the last space or after the last '/' that fits, else where the text stops fitting (at
    least one character a row). `*pos` moves to the start of the next row, past the spaces of the break; it is the length of the line when the line is done. */
uint32_t dk_page_row(const dk_canvas *c, const char *text, uint32_t *pos, int32_t room);
#endif
