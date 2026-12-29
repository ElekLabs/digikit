/* dkm_wrap.h: the package's one wrapping of a text by width (core/ui-components, src/scroll_page.c), which the menu's pages use. Both are parts of the system package, so the call is
   package-internal, declared here as the menu's other package-internal calls are (dkm_browser.h): no runtime or SDK export. Hand-written. */
#ifndef DKM_WRAP_H
#define DKM_WRAP_H
#include <stdint.h>
#include <dk/platform/canvas.h>

/* The next row of `text` from `*pos`, wrapped to `room` columns: its length. A line breaks at the last space or after the last '/' that fits, else where the text stops fitting (one character at
   least). `*pos` moves to the start of the next row; it is the length of the text when the text is done. */
uint32_t dk_page_row(const dk_canvas *c, const char *text, uint32_t *pos, int32_t room);
#endif
