/* The one place that turns a module's `dk_canvas` calls (<dk/platform/canvas.h>: top-left origin, clipped) into the firmware's drawing calls
   (text y counted from the screen bottom; rectangle origin set by `rect_from_bottom`). No firmware call is here: canvas_fw.c gives the firmware side as a
   `ui_canvas_fw`, the host test gives a recorder (runtime/platform/ui/host/tests/canvas.rs).
   Clipping: a rectangle is cut to the screen; a frame draws only the edges that lie on the screen (its corners are not moved); a text whose box
   (its width, the `font_h` rows of its font) does not touch the screen is not drawn; a text that touches it is passed on whole, and the firmware cuts it.
   `blit` and `glyph` cut a bitmap to the screen themselves (the columns and rows that lie off it are dropped) and pass the firmware the bitmap with its rows
   turned bottom-up, as the firmware's Bitmap holds them, and a mask of the lit pixels (only they are written, as the text is ORed in). */
#ifndef DK_UI_CANVAS_MAP_H
#define DK_UI_CANVAS_MAP_H
#include <stdint.h>
#include <dk/platform/canvas.h>

/* The firmware's Bitmap as `blit` reads a source (ports/fw/draw.toml `cf.draw.fn.blit`): the vtable word of the bitmap it is drawn onto, width, height, the 32-row
   bands of a column and the pixel and mask words (one uint32_t per column, bit 31 is the bottom row; 32-bit pointers on the ColdFire). */
typedef struct ui_canvas_bitmap {
    uint32_t vptr, width, height, bands;
    const uint32_t *pixels, *mask;
} ui_canvas_bitmap;

typedef struct ui_canvas_fw {
    void *bitmap; /* the screen Bitmap of this frame, passed back to every call */
    uint32_t width, height;
    uint32_t font_h[2]; /* rows the glyph box of each font covers (dk_font index) */
    uint8_t
        rect_from_bottom; /* 1: the rectangle calls count y from the screen bottom like the text call */
    /* y_up: the row of the text's bottom edge, counted up from the screen bottom; `font` is a dk_font */
    void (*text)(void *bitmap, int32_t font, int32_t x, int32_t y_up, const char *s);
    void (*fill)(void *bitmap, int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t color);
    void (*invert)(void *bitmap, int32_t x0, int32_t y0, int32_t x1, int32_t y1);
    int32_t (*text_width)(int32_t font, const char *s);
    uint32_t
        bitmap_vptr; /* the vtable word of the screen Bitmap, copied into the header of a blitted bitmap */
    /* The firmware blit: `src` onto `bitmap` with its bottom-left pixel at x, y_up (y counted up from the screen bottom); the mask says which pixels are written */
    void (*blit)(void *bitmap, const ui_canvas_bitmap *src, int32_t x, int32_t y_up);
} ui_canvas_fw;

/* A tool screen's canvas: the `dk_canvas` a module draws on (first, so `self` of every call is a pointer to it) and the firmware side it draws through. */
typedef struct ui_canvas {
    dk_canvas canvas;
    const ui_canvas_fw *fw;
} ui_canvas;

/* Fill `c` with the calls that draw through `fw` (which must stay valid as long as `c` is used: the draw callback). The state is in `c`, so any number of
   canvases can exist; a canvas is never copied. Nothing to release. */
void ui_canvas_bind(ui_canvas *c, const ui_canvas_fw *fw);

/* Paint the whole canvas with 0 (off): the start of a full-screen page (module_views.c), whose `draw` then adds what it shows. */
void ui_canvas_clear(ui_canvas *c);

#endif
