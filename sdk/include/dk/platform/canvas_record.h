/**
 * @file dk/platform/canvas_record.h
 *
 * A recording canvas passes each call to another canvas and reports the box of each text.
 *
 * Use it in a device test that compares a screen with a picture from the computer. The two draw text with different fonts, so the test ignores the pixels in the text boxes.
 * Call `dk_recorder_make` with the canvas, your function and your argument, and draw on the `canvas` member. */
#ifndef DK_PLATFORM_CANVAS_RECORD_H
#define DK_PLATFORM_CANVAS_RECORD_H
/* For maintainers: the box is x, y, the measured width and the font rows (DK_FONT_*_HEIGHT plus DK_FONT_*_BEARING, one margin row more for the small font; finding 203 section 1). The boxes come from the draw itself,
   never from a layout computed again. Used by the fixtures test/design-stories and test/demo-machine. */
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/font_metrics.h>

/** Receives the box of each text call: x, y, width and height on the wrapped canvas. */
typedef void dk_record_note(void *arg, int32_t x, int32_t y, int32_t w, int32_t h);

/** A recording canvas. */
typedef struct dk_recorder {
    dk_canvas canvas;     /**< the canvas to draw on */
    const dk_canvas *box; /**< the canvas that receives the calls */
    dk_record_note *note; /**< called for each text call */
    void *arg;            /**< given to `note` */
} dk_recorder;

#define DK_REC_BOX(self) (((const dk_recorder *)(self))->box)

/** Reports the box of the text, then passes `text` on. */
static void dk_rec_text(const dk_canvas *self, int32_t x, int32_t y, const char *t)
{
    const dk_recorder *r = (const dk_recorder *)self;
    r->note(r->arg, x, y, r->box->text_width(r->box, t), 8);
    r->box->text(r->box, x, y, t);
}
/** Passes `fill_rect` on to the wrapped canvas. */
static void dk_rec_fill_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                             int32_t color)
{
    DK_REC_BOX(self)->fill_rect(DK_REC_BOX(self), x0, y0, x1, y1, color);
}
/** Passes `invert_rect` on to the wrapped canvas. */
static void dk_rec_invert_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1,
                               int32_t y1)
{
    DK_REC_BOX(self)->invert_rect(DK_REC_BOX(self), x0, y0, x1, y1);
}
/** Passes `frame_rect` on to the wrapped canvas. */
static void dk_rec_frame_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                              int32_t color)
{
    DK_REC_BOX(self)->frame_rect(DK_REC_BOX(self), x0, y0, x1, y1, color);
}
/** Passes `text_width` on to the wrapped canvas. */
static int32_t dk_rec_text_width(const dk_canvas *self, const char *t)
{
    return DK_REC_BOX(self)->text_width(DK_REC_BOX(self), t);
}
/** Reports the box of the text, then passes `text_in` on. */
static void dk_rec_text_in(const dk_canvas *self, int32_t x, int32_t y, dk_font font, const char *t)
{
    const dk_recorder *r = (const dk_recorder *)self;
    /* the box and the rows of the glyphs below it; the small box keeps one more row of margin (7 + 1) */
    r->note(r->arg, x, y, r->box->text_width_in(r->box, font, t),
            font == DK_FONT_LARGE ? DK_FONT_LARGE_HEIGHT + DK_FONT_LARGE_BEARING
                                  : DK_FONT_SMALL_HEIGHT + DK_FONT_SMALL_BEARING + 1);
    r->box->text_in(r->box, x, y, font, t);
}
/** Passes `text_width_in` on to the wrapped canvas. */
static int32_t dk_rec_text_width_in(const dk_canvas *self, dk_font font, const char *t)
{
    return DK_REC_BOX(self)->text_width_in(DK_REC_BOX(self), font, t);
}
/** Passes `blit` on to the wrapped canvas. */
static void dk_rec_blit(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h,
                        int32_t x, int32_t y)
{
    DK_REC_BOX(self)->blit(DK_REC_BOX(self), columns, w, h, x, y);
}
/** Passes `glyph` on to the wrapped canvas. */
static void dk_rec_glyph(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x,
                         int32_t y)
{
    DK_REC_BOX(self)->glyph(DK_REC_BOX(self), g, frame, x, y);
}
/** Passes `text_height_in` on to the wrapped canvas. */
static int32_t dk_rec_text_height_in(const dk_canvas *self, dk_font font)
{
    return DK_REC_BOX(self)->text_height_in(DK_REC_BOX(self), font);
}

/** Makes a recorder over `box`, of the same size.
    @param box the canvas that receives the calls
    @param note called for each text call
    @param arg given to `note` */
static inline dk_recorder dk_recorder_make(const dk_canvas *box, dk_record_note *note, void *arg)
{
    dk_recorder r = {{box->width, box->height, dk_rec_text, dk_rec_fill_rect, dk_rec_invert_rect,
                      dk_rec_frame_rect, dk_rec_text_width, dk_rec_text_in, dk_rec_text_width_in,
                      dk_rec_blit, dk_rec_glyph, dk_rec_text_height_in},
                     box,
                     note,
                     arg};
    return r;
}
#endif
