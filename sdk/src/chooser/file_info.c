/* The INFO lines of a file in the chooser (<dk/chooser/logic.h>). */
#include "info_lines.h"
#include <dk/chooser/logic.h>
#include <dk/core/path.h>
#include <dk/core/text.h>

/* The lines of a file: its name, its path (the folder and the name joined; "" when they do not fit a path) and, when the size is known, its size. */
static uint32_t file_walk(const dk_chooser_row *e, const char *dir, uint32_t want, char *out,
                          uint32_t cap)
{
    dk_info_lines w = {want, 0, cap, out};
    char path[DK_CHOOSER_PATH], num[12];
    if (!e)
        return 0;
    dk_info_lines_put(&w, e->name);
    dk_info_lines_put(&w, dk_path_join(path, sizeof path, dir ? dir : "", e->name) ? path : "");
    if (e->size) {
        dk_text_utoa(num, e->size);
        dk_info_lines_put_parts(&w, "SIZE ", num, " BYTES");
    }
    return w.n;
}

uint32_t dk_sample_file_info_count(const dk_chooser_row *entry)
{
    return file_walk(entry, "", 0, 0, 0);
}

void dk_sample_file_info_line(const dk_chooser_row *entry, const char *dir, uint32_t i, char *out,
                              uint32_t cap)
{
    if (!out || cap == 0)
        return;
    out[0] = 0;
    file_walk(entry, dir, i, out, cap);
}
