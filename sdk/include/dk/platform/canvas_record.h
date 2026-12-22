/* <dk/platform/canvas_record.h>: a recording canvas for the device tests of the stories. It forwards every call to the canvas it wraps and reports the box of each text call (x, y, measured width, the box rows
   of the font, DK_FONT_*_HEIGHT plus DK_FONT_*_BEARING, with one margin row for the small font; finding 203 section 1) to `note`: the device draws text with the firmware font and the host goldens with ours, so a test compares the pixels outside these boxes (the
   boxes come from the draw itself, never from a layout computed again). Used by the fixtures test/design-stories and test/demo-machine. */
#ifndef DK_PLATFORM_CANVAS_RECORD_H
#define DK_PLATFORM_CANVAS_RECORD_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/font_metrics.h>

/** Called with the box (x, y, width, height in the wrapped canvas) of each text call. */
typedef void dk_record_note(void *arg, int32_t x, int32_t y, int32_t w, int32_t h);

/** A recording canvas: `dk_canvas` embedded first, the canvas it wraps and the callback after it. */
typedef struct dk_recorder {
    dk_canvas canvas; /**< the canvas to draw on: forwards to `box` and reports text to `note` */
    const dk_canvas *box; /**< the canvas it wraps */
    dk_record_note *note; /**< called for each text call */
    void *arg;            /**< passed to `note` */
} dk_recorder;

#define DK_REC_BOX(self) (((const dk_recorder *)(self))->box)

/** The recorder's `text` call (reports the box). */
static void dk_rec_text(const dk_canvas *self, int32_t x, int32_t y, const char *t)
{
    const dk_recorder *r = (const dk_recorder *)self;
    r->note(r->arg, x, y, r->box->text_width(r->box, t), 8);
    r->box->text(r->box, x, y, t);
}
/** The recorder's `fill_rect` call (forwarded). */
static void dk_rec_fill_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                             int32_t color)
{
    DK_REC_BOX(self)->fill_rect(DK_REC_BOX(self), x0, y0, x1, y1, color);
}
/** The recorder's `invert_rect` call (forwarded). */
static void dk_rec_invert_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1,
                               int32_t y1)
{
    DK_REC_BOX(self)->invert_rect(DK_REC_BOX(self), x0, y0, x1, y1);
}
/** The recorder's `frame_rect` call (forwarded). */
static void dk_rec_frame_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                              int32_t color)
{
    DK_REC_BOX(self)->frame_rect(DK_REC_BOX(self), x0, y0, x1, y1, color);
}
/** The recorder's `text_width` call (forwarded). */
static int32_t dk_rec_text_width(const dk_canvas *self, const char *t)
{
    return DK_REC_BOX(self)->text_width(DK_REC_BOX(self), t);
}
/** The recorder's `text_in` call (reports the box). */
static void dk_rec_text_in(const dk_canvas *self, int32_t x, int32_t y, dk_font font, const char *t)
{
    const dk_recorder *r = (const dk_recorder *)self;
    /* the box and the rows the firmware draws its glyphs below it; the small box keeps the one row of margin it always had (7 + 1) */
    r->note(r->arg, x, y, r->box->text_width_in(r->box, font, t),
            font == DK_FONT_LARGE ? DK_FONT_LARGE_HEIGHT + DK_FONT_LARGE_BEARING
                                  : DK_FONT_SMALL_HEIGHT + DK_FONT_SMALL_BEARING + 1);
    r->box->text_in(r->box, x, y, font, t);
}
/** The recorder's `text_width_in` call (forwarded). */
static int32_t dk_rec_text_width_in(const dk_canvas *self, dk_font font, const char *t)
{
    return DK_REC_BOX(self)->text_width_in(DK_REC_BOX(self), font, t);
}
/** The recorder's `blit` call (forwarded). */
static void dk_rec_blit(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h,
                        int32_t x, int32_t y)
{
    DK_REC_BOX(self)->blit(DK_REC_BOX(self), columns, w, h, x, y);
}
/** The recorder's `glyph` call (forwarded). */
static void dk_rec_glyph(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x,
                         int32_t y)
{
    DK_REC_BOX(self)->glyph(DK_REC_BOX(self), g, frame, x, y);
}
/** The recorder's `text_height_in` call (forwarded). */
static int32_t dk_rec_text_height_in(const dk_canvas *self, dk_font font)
{
    return DK_REC_BOX(self)->text_height_in(DK_REC_BOX(self), font);
}

/** A recorder over `box`, of its size, reporting every text call to `note(arg, ...)`. */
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
