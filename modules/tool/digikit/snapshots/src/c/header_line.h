/* header_line: what the line over the firmware's page says: an icon, the words at the left and the words at the right. */
#ifndef DK_SNAPSHOTS_HEADER_LINE_H
#define DK_SNAPSHOTS_HEADER_LINE_H
#include <dk/design/glyph.h>

#define HEADER_WORDS_BYTES 32
#define HEADER_RIGHT_BYTES 16

typedef struct header_line {
    const dk_glyph *icon; /* or 0 */
    char words[HEADER_WORDS_BYTES];
    char right[HEADER_RIGHT_BYTES];
} header_line;

#endif
