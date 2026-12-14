/** A small header with one of each shape the extractor reads. */
export const fixtureHeader = `/* <dk/demo/widget.h>: a widget that draws a box. Hand-written.

   Call dk_widget_draw from the draw callback. */
#ifndef DK_WIDGET_H
#define DK_WIDGET_H
#include <stdint.h>

/** The shapes of a widget. */
typedef enum dk_shape {
    DK_SHAPE_BOX = 0, /* a filled box */
    /** An outline. */
    DK_SHAPE_FRAME = 1,
} dk_shape;

typedef struct dk_widget_api {
    uint32_t width, height;
    /* Width of \`text\` in pixels; 0 for NULL. */
    int32_t (*text_width)(const char *text);
    void (*undocumented)(int32_t x);
} dk_widget_api;

/**
 * Draws a widget.
 *
 * @param x left edge, in pixels
 * @param shape which shape to draw
 * @return 0 on success
 * @since 0.7.0
 * @note Valid only during draw.
 * @code
 * dk_widget_draw(0, DK_SHAPE_BOX);
 * @endcode
 */
int32_t dk_widget_draw(int32_t x, dk_shape shape);

/** Wrong parameter name.
 * @param y not a parameter
 */
void *dk_widget_find(const char *name);

/* Plain comment: becomes the description. */
static inline uint32_t dk_widget_size(void)
{
    return 4;
}
#endif
`;
