#include "info_lines.h"
#include <dk/core/text.h>

void dk_info_lines_put(dk_info_lines *lines, const char *text)
{
    if (lines->out && lines->n == lines->want)
        dk_text_copy(lines->out, lines->cap, text);
    lines->n++;
}

void dk_info_lines_put_parts(dk_info_lines *lines, const char *a, const char *b, const char *c)
{
    char line[48];
    uint32_t n = dk_text_append(line, sizeof line, 0, a);
    n = dk_text_append(line, sizeof line, n, b);
    dk_text_append(line, sizeof line, n, c);
    dk_info_lines_put(lines, line);
}
