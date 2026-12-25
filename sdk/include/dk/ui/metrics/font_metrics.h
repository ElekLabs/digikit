/**
 * @file dk/ui/metrics/font_metrics.h
 * These are the sizes of the characters of the small and the large font of the stock firmware.
 */
#ifndef DK_UI_METRICS_FONT_METRICS_H
#define DK_UI_METRICS_FONT_METRICS_H

/** The first and last character with a width, the height of each font, the rows that the firmware draws a glyph below the top of its box, and the pixels between two characters. */
enum {
#include "font_metrics_values.inc"
};

/**
 * Returns the width of one character. A text is as wide as its characters plus the spacing between them.
 * @param large not 0 for the large font, 0 for the small font
 * @param ch the character
 * @return the width in pixels; 0 outside `DK_FONT_FIRST_CHAR` to `DK_FONT_LAST_CHAR`
 */
static inline int dk_font_char_width(int large, int ch)
{
    static const unsigned char small[] = {
#include "font_widths_small.inc"
    };
    static const unsigned char big[] = {
#include "font_widths_large.inc"
    };
    if (ch < DK_FONT_FIRST_CHAR || ch > DK_FONT_LAST_CHAR)
        return 0;
    return (large ? big : small)[ch - DK_FONT_FIRST_CHAR];
}

#endif
