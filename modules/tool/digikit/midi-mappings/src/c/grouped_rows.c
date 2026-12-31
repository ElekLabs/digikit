/* grouped_rows: see grouped_rows.h. */
#include "grouped_rows.h"

int grouped_rows_at(uint32_t items, grouped_item_fn *item, const void *arg, uint32_t row,
                    grouped_row *out, uint32_t *rows)
{
    uint32_t at = 0, position = 0, last = 0, group = 0;
    int found = 0;
    for (uint32_t i = 0; i < items; i++) {
        if (!item(arg, i, &group))
            continue;
        if (position && group != last) {
            if (at++ == row) {
                *out = (grouped_row){-1, group, position};
                found = 1;
            }
        }
        if (at++ == row) {
            *out = (grouped_row){(int32_t)i, group, position};
            found = 1;
        }
        position++;
        last = group;
    }
    *rows = at;
    return found;
}
