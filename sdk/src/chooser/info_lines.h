/* The lines of an INFO page: one walk over the lines of a page. `n` counts the lines put so far, and line `want` is copied into `out` (cut to `cap`) when it comes. A count is a
   walk with no `out`. The slot (sample/slot_text.c) and the file (file_info.c) put their lines in the order they show, so the count and the text come from the same code. */
#ifndef DK_SDK_CHOOSER_INFO_LINES_H
#define DK_SDK_CHOOSER_INFO_LINES_H
#include <stdint.h>

typedef struct dk_info_lines {
    uint32_t want, n, cap;
    char *out;
} dk_info_lines;

/** Puts one line. */
void dk_info_lines_put(dk_info_lines *lines, const char *text);

/** Puts a line of three parts. */
void dk_info_lines_put_parts(dk_info_lines *lines, const char *a, const char *b, const char *c);

#endif
