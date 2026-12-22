/**
 * @file font_metrics.h
 * @brief The stock text metrics of the two fonts: small (the stock UI font) and large (the large ROM font).
 *
 * The widths are the firmware's glyph widths, identical on the two devices measured and matched by
 * content on the third [O] (docs/findings/206-digikit-font-metrics.md). The advance of a character is
 * its width plus the spacing; a string is the sum of its widths plus one spacing between neighbours.
 *
 * The numbers live in the data files font_metrics_values.inc, font_widths_small.inc and
 * font_widths_large.inc, written by `mise run glyphs:font` from
 * sdk/design/sets/<default set>/fonts/metrics.mjs; this header holds the code.
 */
#ifndef DK_UI_METRICS_FONT_METRICS_H
#define DK_UI_METRICS_FONT_METRICS_H

/**
 * Font constants: DK_FONT_FIRST_CHAR and DK_FONT_LAST_CHAR bound the characters that have a width;
 * DK_FONT_SMALL_HEIGHT and DK_FONT_LARGE_HEIGHT are the rows of the glyph box;
 * DK_FONT_SMALL_BEARING and DK_FONT_LARGE_BEARING are the rows the firmware draws the glyphs below the box top;
 * DK_FONT_SMALL_SPACING and DK_FONT_LARGE_SPACING are the pixels between two characters.
 */
enum {
#include "font_metrics_values.inc"
};

/**
 * The width in pixels of one character.
 *
 * @param large non-zero for the large font, 0 for the small one
 * @param ch the character
 * @return its width, or 0 outside DK_FONT_FIRST_CHAR..DK_FONT_LAST_CHAR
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
