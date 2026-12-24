/* <dk/platform/canvas.h>: the one drawing surface of a module. A tool screen (`dk_ui_view_desc.draw` of <dk/platform/ui.h>) and a machine
   page (`dk_machine_page_set_canvas`, <dk/page/page.h>) both draw on a `dk_canvas`. Hand-written (sdk/decl declares calls and handles, not structs).

   Coordinates
   - The origin is the top-left pixel on every device. x grows to the right. y grows down.
   - The canvas clips coordinates that are outside the screen.
   - A rectangle can have its corners in any order. Both corners are inside the rectangle.
   - `color` 1 sets the pixels. `color` 0 clears them.

   Text
   - `text` draws with the stock UI font. y is the top row of the text. x is the left edge.
   - The glyphs are drawn over the pixels that are there: lit glyph pixels are set and the other pixels keep their value. To get a clean background, clear the area with `fill_rect` first.
   - `text_in` and `text_width_in` take a font. DK_FONT_SMALL is the stock UI font that `text` uses.
     DK_FONT_LARGE is the large ROM font. Its box is 15 rows high. It has A to Z, 0 to 9, the space and the symbols `~!@#$%^&()_+-=`.
     A device without the large font uses the small font to draw and to measure.
   - `y` is the top row of the glyph box of the font. `text_height_in` returns the height of that box.
     A text drawn at `y` covers the rows y to y + height - 1.
   - A canvas draws and measures at most 32 characters per `text`, `text_in`, `text_width` or `text_width_in` call. It ignores the rest.
     32 small-font characters fill the screen width.
   - On every provider, a text draws only its visible part. A text whose box misses the canvas draws nothing.
     Otherwise the firmware text call cuts it: it cuts the rows above and below the canvas.
     It draws a character only when the whole character box is between the left edge and the right edge.
   - A box (<dk/platform/sub_canvas.h>) does not use the firmware row clip. It cuts a text by whole lines.
     At the edge of the bitmap, it lets a partial line through, and the bitmap cuts that line.

   Bitmaps
   - `blit` draws a 1-bit bitmap in the layout of <dk/design/glyph.h>. It has one uint32_t per column. Bit 31 is row 0.
     A set bit is a lit pixel. `blit` writes only the lit pixels. The other pixels keep their value.
   - `glyph` draws frame `frame` of a `dk_glyph`. If `frame` is too large, the call uses the last frame.
     <dk/design/glyph.h> `dk_glyph_frame_at` picks a frame from a value. x and y are the top-left pixel of the glyph.
   - `blit` and `glyph` clip to the canvas.

   Versions
   - A canvas has no size field and no version field.
   - A module that calls `blit` or `glyph`, or that passes `self`, needs a provider that has them.
     The loader checks this with the `since` of the import that gives out the canvas:
     `dk_ui_view_open` 0.18.1 of the runtime, `dk_machine_page_set_canvas` 0.13.0 of machines.

   Calls and ownership
   - Every call takes the canvas it works on as its first argument, `self`, as the calls of a C toolkit do: `c->text(c, x, y, s)`.
   - The provider of a canvas puts a `dk_canvas` as the first member of its own struct. It finds its state through `self` (a cast of the pointer).
     Nothing is kept in a static.
   - So a canvas can be built from another canvas. `dk_canvas_sub` of <dk/platform/sub_canvas.h> makes a box.
     The box moves and clips the coordinates and calls its parent.
     A component that draws on a `const dk_canvas *` works on a screen, on a page or in a box, and does not know which.
   - The layout of the struct is fixed: the width and the height, then ten calls (48 bytes on the ColdFire). The state of the provider follows it.
   - DO NOT COPY A dk_canvas. A copy has no provider state. A provider that reads a copy reads memory that is not its state (undefined behaviour).
     Use the canvas where the provider made it, and pass the pointer you received.
   - The machines provider refuses a `self` that has no tag, when it can; the tool-screen provider cannot check this.
   - The provider owns the canvas. The calls are valid only during `draw`.
     Do not keep the pointer. Do not call the functions from another callback. Callbacks run in the UI task. */
#ifndef DK_CANVAS_H
#define DK_CANVAS_H
#include <stdint.h>
#include <dk/design/glyph.h>

/** The most characters a canvas draws or measures per call; it ignores the rest. */
enum { DK_CANVAS_TEXT_MAX = 32 };

/** The fonts of `text_in` and `text_width_in`. */
typedef enum dk_font {
    DK_FONT_SMALL = 0, /**< the stock UI font, the font of `text` */
    DK_FONT_LARGE = 1, /**< the large ROM font, 15 rows high */
} dk_font;

typedef struct dk_canvas dk_canvas; /* also declared by <dk/shared/imports.h> */
/**
 * A drawing surface: its size and the calls that draw on it. Do not copy it. See the top of this file.
 */
struct dk_canvas {
    uint32_t width, height; /**< the size in pixels */
    /** Draws `text` in the small font at (x, y): x is the left edge, y the top row. ORs the glyphs into the pixels. Draws at most 32 characters; NULL draws nothing. */
    void (*text)(const dk_canvas *self, int32_t x, int32_t y, const char *text);
    /** Sets (`color` 1) or clears (`color` 0) the pixels in the rectangle, corners included. */
    void (*fill_rect)(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                      int32_t color);
    /** Inverts the pixels in the rectangle, corners included. */
    void (*invert_rect)(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1);
    /** Draws the one-pixel outline of the rectangle with `color`. */
    void (*frame_rect)(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                       int32_t color);
    /** Returns the width in pixels of `text` drawn in the small font. Returns 0 for NULL. */
    int32_t (*text_width)(const dk_canvas *self, const char *text);
    /** Draws `text` in `font`: x is the left edge, y the top row of the glyph box. */
    void (*text_in)(const dk_canvas *self, int32_t x, int32_t y, dk_font font, const char *text);
    /** Returns the width in pixels of `text` drawn in `font`. Returns 0 for NULL. */
    int32_t (*text_width_in)(const dk_canvas *self, dk_font font, const char *text);
    /** Draws a bitmap of `w` columns and `h` rows (at most 32) with its top-left pixel at (x, y). Writes the lit pixels only. */
    void (*blit)(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h, int32_t x,
                 int32_t y);
    /** Draws frame `frame` of `g` with its top-left pixel at (x, y). Uses the last frame when `frame` is too large. */
    void (*glyph)(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x, int32_t y);
    /**
     * Returns the height of the glyph box of a font. A text drawn with `text_in` (or `text` for DK_FONT_SMALL) covers this many rows from its `y`.
     * @param self the canvas
     * @param font the font; any value except DK_FONT_LARGE means the small font
     * @return the height in pixels (DK_FONT_SMALL_HEIGHT or DK_FONT_LARGE_HEIGHT); the same on every provider
     */
    int32_t (*text_height_in)(const dk_canvas *self, dk_font font);
};

#endif
