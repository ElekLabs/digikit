/* page_line: the line under the title of the page, from the page's values: snapshot_page_line of snapshot_page.h. A file of its own, so that the stories draw the page
   without the store behind it. */
#include "snapshot_page.h"

#include <dk/core/text.h>

void snapshot_page_line(const snapshot_page *page, char *out)
{
    const uint32_t cap = SNAPSHOT_LINE_BYTES;
    const uint32_t bit = 1u << (page->cursor - 1);
    char number[12];
    if (page->said) {
        dk_text_copy(out, cap, page->said);
        return;
    }
    if (!page->saved && !page->broken) {
        dk_text_copy(out, cap, "NO SNAPSHOTS");
        return;
    }
    dk_text_utoa(number, page->cursor);
    uint32_t n = dk_text_append(out, cap, 0, number);
    n = dk_text_append(out, cap, n, ": ");
    if (page->broken & bit) {
        dk_text_append(out, cap, n, "CANNOT READ");
        return;
    }
    if (!(page->saved & bit)) {
        dk_text_append(out, cap, n, "EMPTY");
        return;
    }
    const uint32_t knobs = page->knobs[page->cursor - 1];
    dk_text_utoa(number, knobs);
    n = dk_text_append(out, cap, n, number);
    n = dk_text_append(out, cap, n, knobs == 1 ? " KNOB" : " KNOBS");
    if (page->on == page->cursor)
        dk_text_append(out, cap, n, ", ON");
}
