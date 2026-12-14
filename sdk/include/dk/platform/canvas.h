/* <dk/platform/canvas.h>: the one drawing surface of a module: a tool screen (`dk_ui_view_desc.draw` of <dk/platform/ui.h>) and a machine
   page (`dk_machine_page_set_canvas`, <dk/page/page.h>) both draw on a `dk_canvas`; the type has nothing of either in it. Hand-written
   (sdk/decl declares calls and handles, not structs).

   The origin is the top-left pixel for every call: x grows to the right and y grows down, whatever the device's own text and
   rectangle conventions are. Coordinates outside the screen are clipped. Rectangle corners may come in any order and are inclusive.
   `color`: 1 sets the pixels, 0 clears them. `text` draws with the stock UI font, with y the top row of the text and x its left edge;
   the glyphs are ORed into what is there (clear the area first with `fill_rect` for a clean background).
   `text_in` and `text_width_in` take the font: DK_FONT_SMALL is the stock UI font that `text` uses; DK_FONT_LARGE is the large ROM font (a taller box, 15 rows, with A to Z, 0 to 9,
   the space and the symbols of the naming screen `~!@#$%^&()_+-=`). A device without the large font draws and measures with the small one. `y` is the top row of the glyph box of
   the font. `blit` and `glyph` come last. `blit` draws a 1-bit bitmap in the layout of <dk/design/glyph.h> (one uint32_t per column, bit 31 is
   row 0, a set bit is a lit pixel; only the lit pixels are written, the others leave what is there); `glyph` draws frame `frame` of a `dk_glyph` (clamped
   to its last frame; <dk/design/glyph.h> `dk_glyph_frame_at` picks one from a value), x and y being the top-left pixel of the glyph. Both clip to the canvas.
   A canvas has no size or version field: a module that calls `blit` or `glyph` needs the provider that has them, which the loader checks through the
   `since` of the import that hands out the canvas (`dk_ui_view_open` 0.17.3 of the runtime, `dk_machine_page_set_canvas` 0.12.0 of machines).
   The functions are valid only during `draw`. Do not keep the pointer or call them from another callback. Callbacks run in the UI task. */
#ifndef DK_CANVAS_H
#define DK_CANVAS_H
#include <stdint.h>
#include <dk/design/glyph.h>

/* The fonts of `text_in` and `text_width_in`. */
typedef enum dk_font {
    DK_FONT_SMALL = 0,
    DK_FONT_LARGE = 1,
} dk_font;

typedef struct dk_canvas dk_canvas; /* also declared by <dk/gen/imports.h> */
struct dk_canvas {
    uint32_t width, height;
    void (*text)(int32_t x, int32_t y, const char *text);
    void (*fill_rect)(int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t color);
    /* Inverts the pixels inside the rectangle. */
    void (*invert_rect)(int32_t x0, int32_t y0, int32_t x1, int32_t y1);
    /* The one-pixel outline of the rectangle. */
    void (*frame_rect)(int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t color);
    /* Width in pixels of `text` drawn with `text`; 0 for NULL. */
    int32_t (*text_width)(const char *text);
    /* `text` with a font; x is the left edge and y the top row of the glyph box. */
    void (*text_in)(int32_t x, int32_t y, dk_font font, const char *text);
    /* Width in pixels of `text` drawn with `font`; 0 for NULL. */
    int32_t (*text_width_in)(dk_font font, const char *text);
    /* A `w` x `h` bitmap (h at most 32) of `w` columns at (x, y), its top-left pixel. */
    void (*blit)(const uint32_t *columns, uint32_t w, uint32_t h, int32_t x, int32_t y);
    /* Frame `frame` of `g` at (x, y), its top-left pixel. */
    void (*glyph)(const dk_glyph *g, uint32_t frame, int32_t x, int32_t y);
};

#endif
