/* <dk/platform/canvas.h>: the one drawing surface of a module: a tool screen (`dk_ui_view_desc.draw` of <dk/platform/ui.h>) and a machine
   page (`dk_machine_page_set_canvas`, <dk/page/page.h>) both draw on a `dk_canvas`; the type has nothing of either in it. Hand-written
   (sdk/decl declares calls and handles, not structs).

   The origin is the top-left pixel for every call: x grows to the right and y grows down, whatever the device's own text and
   rectangle conventions are. Coordinates outside the screen are clipped. Rectangle corners may come in any order and are inclusive.
   Text draws the visible part, on every provider: a text whose box misses the canvas draws nothing, otherwise the firmware text call cuts it: the rows above
   and below the canvas are cut, and a character is drawn only when its box lies wholly between the left and the right edge. A box (<dk/platform/sub_canvas.h>) has no row clip of the firmware's kind: it
   cuts a text by whole lines, except at the edge of the bitmap, where it lets a partial line through for the bitmap to cut.
   `color`: 1 sets the pixels, 0 clears them. `text` draws with the stock UI font, with y the top row of the text and x its left edge;
   the glyphs are ORed into what is there (clear the area first with `fill_rect` for a clean background).
   `text_in` and `text_width_in` take the font: DK_FONT_SMALL is the stock UI font that `text` uses; DK_FONT_LARGE is the large ROM font (a taller box, 15 rows, with A to Z, 0 to 9,
   the space and the symbols of the naming screen `~!@#$%^&()_+-=`). A device without the large font draws and measures with the small one. `y` is the top row of the glyph box of
   the font, which `text_height_in` returns (a text drawn at `y` covers the rows y to y + height - 1). `blit` and `glyph` come last, then `text_height_in`. `blit` draws a 1-bit bitmap in the layout of <dk/design/glyph.h> (one uint32_t per column, bit 31 is
   row 0, a set bit is a lit pixel; only the lit pixels are written, the others leave what is there); `glyph` draws frame `frame` of a `dk_glyph` (clamped
   to its last frame; <dk/design/glyph.h> `dk_glyph_frame_at` picks one from a value), x and y being the top-left pixel of the glyph. Both clip to the canvas.
   A canvas has no size or version field: a module that calls `blit` or `glyph`, or that passes `self`, needs the provider that has them, which the loader checks through the
   `since` of the import that hands out the canvas (`dk_ui_view_open` 0.18.1 of the runtime, `dk_machine_page_set_canvas` 0.13.0 of machines).
   A canvas draws and measures at most 32 characters of a text per `text`, `text_in`, `text_width` or `text_width_in` call, on every provider (32 small-font characters fill the
   screen width); the rest of a longer text is ignored.
   Every call takes the canvas it is called on as its first argument, `self`, as the calls of a C toolkit do: `c->text(c, x, y, s)`. The provider of a canvas
   embeds a `dk_canvas` as the first member of its own struct and finds its state through `self` (a cast of the pointer); nothing is kept in a static. This
   is what lets a canvas be built from another one: `dk_canvas_sub` of <dk/platform/sub_canvas.h> is a box that translates and clips and calls its parent,
   and a component drawn on a `const dk_canvas *` works on a screen, on a page or in a box without knowing which. The layout of the struct is fixed (the
   width and height, then the ten calls: 48 bytes on the ColdFire); a provider's own state follows it, so a canvas is used where the provider made it and
   is never copied (a copy has no provider state): a module passes the pointer it was handed.
   DO NOT COPY A dk_canvas; pass the pointer you were given. A copy makes a provider read memory that is not its state (undefined behaviour); the machines provider refuses a
   `self` that lacks its tag, best effort, the tool-screen provider cannot tell.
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

typedef struct dk_canvas dk_canvas; /* also declared by <dk/shared/imports.h> */
struct dk_canvas {
    uint32_t width, height;
    void (*text)(const dk_canvas *self, int32_t x, int32_t y, const char *text);
    void (*fill_rect)(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                      int32_t color);
    /* Inverts the pixels inside the rectangle. */
    void (*invert_rect)(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1);
    /* The one-pixel outline of the rectangle. */
    void (*frame_rect)(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                       int32_t color);
    /* Width in pixels of `text` drawn with `text`; 0 for NULL. */
    int32_t (*text_width)(const dk_canvas *self, const char *text);
    /* `text` with a font; x is the left edge and y the top row of the glyph box. */
    void (*text_in)(const dk_canvas *self, int32_t x, int32_t y, dk_font font, const char *text);
    /* Width in pixels of `text` drawn with `font`; 0 for NULL. */
    int32_t (*text_width_in)(const dk_canvas *self, dk_font font, const char *text);
    /* A `w` x `h` bitmap (h at most 32) of `w` columns at (x, y), its top-left pixel. */
    void (*blit)(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h, int32_t x,
                 int32_t y);
    /* Frame `frame` of `g` at (x, y), its top-left pixel. */
    void (*glyph)(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x, int32_t y);
    /**
     * The height of the glyph box of a font: the rows a text drawn with `text_in` (and `text` for DK_FONT_SMALL) covers from its `y`.
     * @param self the canvas
     * @param font the font; a number that is not DK_FONT_LARGE is the small font
     * @return the height in pixels (6 and 15 on the stock fonts), the same on every provider
     */
    int32_t (*text_height_in)(const dk_canvas *self, dk_font font);
};

#endif
