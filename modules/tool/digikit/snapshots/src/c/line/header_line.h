/* header_line: one line over the firmware's page: an icon, the words at the left and the words at the right. */
#ifndef DK_SNAPSHOTS_HEADER_LINE_H
#define DK_SNAPSHOTS_HEADER_LINE_H
#include <dk/ui/ui.h>

#define HEADER_WORDS_BYTES 32
#define HEADER_RIGHT_BYTES 16
/* the period of the timer that shows lines */
#define HEADER_TICK_MS 50

typedef struct header_line {
    const dk_glyph *icon; /* or 0 */
    char words[HEADER_WORDS_BYTES];
    char right[HEADER_RIGHT_BYTES];
} header_line;

#endif
