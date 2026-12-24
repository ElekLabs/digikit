/**
 * @file dk/platform/canvas.h
 *
 * The canvas is the drawing surface of a module: its size and the calls that draw on it.
 *
 * Use it in the `draw` function of a module screen (<dk/platform/ui.h>) or of a canvas page (<dk/page/page.h>). You get a `const dk_canvas *` and pass it to each call: `c->text(c, x, y, s)`.
 *
 * Coordinates:
 * - (0, 0) is the top-left pixel on each device. x grows to the right and y grows down.
 * - The canvas cuts what is outside it.
 * - A rectangle can have its corners in any order. Both corners are inside the rectangle.
 * - `color` 1 sets the pixels. `color` 0 clears them.
 *
 * Text:
 * - Text draws only the lit pixels of the glyphs. For a clean background, clear the area with `fill_rect` first.
 * - `text` uses DK_FONT_SMALL, the stock UI font. DK_FONT_LARGE is 15 rows high. It has A to Z, 0 to 9, the space and `~!@#$%^&()_+-=`. A device without the large font uses the small font.
 * - A call draws or measures at most 32 characters and ignores the rest. 32 small characters fill the width of the screen.
 * - A text that is fully outside the canvas draws nothing. At an edge, the firmware cuts the rows above and below the canvas.
 *   It draws a character only when the whole character is between the left and the right edge.
 * - A box (<dk/platform/sub_canvas.h>) cuts a text by whole lines. At the edge of the screen, it lets a part of a line through.
 *
 * Bitmaps:
 * - `blit` draws a 1-bit bitmap in the layout of <dk/design/glyph.h>: one uint32_t for each column, and bit 31 is row 0. It draws only the lit pixels.
 * - `glyph` draws one frame of a `dk_glyph`. `dk_glyph_frame_at` of <dk/design/glyph.h> picks a frame for a value.
 *
 * Ownership:
 * - The runtime owns the canvas. It is valid only during `draw`. Do not keep the pointer and do not use it in another callback. `draw` runs in the UI task.
 * - Do not copy a `dk_canvas`. A call on a copy reads memory that is not its state. Always pass the pointer that you got.
 * - A component that draws on a `const dk_canvas *` works on a screen, on a page and in a box.
 *
 * Versions: a canvas has no version field. `blit`, `glyph` and the `self` argument need `dk_ui_view_open` 0.18.1 of the runtime, or `dk_machine_page_set_canvas` 0.13.0 of machines. The module loader checks this. */
#ifndef DK_CANVAS_H
#define DK_CANVAS_H
/* For maintainers: hand-written; sdk/decl declares calls and handles, not structs. The layout is fixed: width, height, then ten calls (48 bytes on the ColdFire); the provider's state follows.
   A provider puts the dk_canvas first in its own struct and finds its state through `self`; nothing is static. The machines provider refuses a `self` without its tag where it can; the tool-screen provider cannot check.
   Every provider draws the visible part of a text only. */
#include <stdint.h>
#include <dk/design/glyph.h>

/** The largest number of characters that one call draws or measures. */
enum { DK_CANVAS_TEXT_MAX = 32 };

/** The fonts of `text_in`, `text_width_in` and `text_height_in`. */
typedef enum dk_font {
    DK_FONT_SMALL = 0, /**< the stock UI font, which `text` uses */
    DK_FONT_LARGE = 1, /**< the large font, 15 rows high */
} dk_font;

typedef struct dk_canvas dk_canvas; /* also declared by <dk/shared/imports.h> */
/**
 * The drawing surface. Do not copy it.
 */
struct dk_canvas {
    uint32_t width, height; /**< the width and the height in pixels */
    /** Draws `text` in the small font. x is the left edge and y is the top row. It draws only the lit pixels. NULL draws nothing. */
    void (*text)(const dk_canvas *self, int32_t x, int32_t y, const char *text);
    /** Sets (`color` 1) or clears (`color` 0) the pixels of the rectangle, corners included. */
    void (*fill_rect)(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                      int32_t color);
    /** Inverts the pixels of the rectangle, corners included. */
    void (*invert_rect)(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1);
    /** Draws the outline of the rectangle, 1 pixel wide, with `color`. */
    void (*frame_rect)(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                       int32_t color);
    /** Returns the width of `text` in pixels in the small font, or 0 for NULL. */
    int32_t (*text_width)(const dk_canvas *self, const char *text);
    /** Draws `text` in `font`. x is the left edge and y is the top row of the glyphs. */
    void (*text_in)(const dk_canvas *self, int32_t x, int32_t y, dk_font font, const char *text);
    /** Returns the width of `text` in pixels in `font`, or 0 for NULL. */
    int32_t (*text_width_in)(const dk_canvas *self, dk_font font, const char *text);
    /** Draws a bitmap of `w` columns and `h` rows (at most 32). (x, y) is its top-left pixel. It draws only the lit pixels. */
    void (*blit)(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h, int32_t x,
                 int32_t y);
    /** Draws frame `frame` of `g`, with its top-left pixel at (x, y). A `frame` that is too large gives the last frame. */
    void (*glyph)(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x, int32_t y);
    /**
     * Returns the number of rows that a text in `font` covers from its `y`.
     * @param self the canvas
     * @param font the font; a value other than DK_FONT_LARGE means the small font
     * @return the height in pixels: DK_FONT_SMALL_HEIGHT or DK_FONT_LARGE_HEIGHT, the same on each device
     */
    int32_t (*text_height_in)(const dk_canvas *self, dk_font font);
};

#endif
