/* Host test of the canvas mapping of core/ui (src/canvas_map.h, the same source core/ui links): a recorder stands for the firmware's drawing calls. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "../../../src/canvas_map.h"

static char log_buf[2048];
static ui_canvas canvas;
static ui_canvas_fw fw;

static void add(const char *fmt, ...) __attribute__((format(printf, 1, 2)));
#include <stdarg.h>
static void add(const char *fmt, ...)
{
    va_list ap;
    size_t n = strlen(log_buf);
    va_start(ap, fmt);
    vsnprintf(log_buf + n, sizeof log_buf - n, fmt, ap);
    va_end(ap);
}

static void r_text(void *bm, int32_t font, int32_t x, int32_t y_up, const char *s)
{
    (void)bm;
    add("%c %d %d %s\n", font ? 'L' : 'T', (int)x, (int)y_up, s);
}
static void r_fill(void *bm, int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t c)
{
    (void)bm;
    add("F %d %d %d %d %d\n", (int)x0, (int)y0, (int)x1, (int)y1, (int)c);
}
static void r_invert(void *bm, int32_t x0, int32_t y0, int32_t x1, int32_t y1)
{
    (void)bm;
    add("I %d %d %d %d\n", (int)x0, (int)y0, (int)x1, (int)y1);
}
/* the small font is 4 pixels for a character, the large one 8 */
static int32_t r_width(int32_t font, const char *s)
{
    return (int32_t)strlen(s) * (font ? 8 : 4);
}

void cv_begin(int rect_from_bottom)
{
    log_buf[0] = 0;
    fw = (ui_canvas_fw){0};
    fw.width = 128;
    fw.height = 64;
    fw.font_h[0] = 6;
    fw.font_h[1] = 15;
    fw.rect_from_bottom = (uint8_t)rect_from_bottom;
    fw.text = r_text;
    fw.fill = r_fill;
    fw.invert = r_invert;
    fw.text_width = r_width;
    ui_canvas_bind(&canvas, &fw);
}
const char *cv_log(void)
{
    return log_buf;
}
uint32_t cv_width(void)
{
    return canvas.canvas.width;
}
uint32_t cv_height(void)
{
    return canvas.canvas.height;
}
void cv_text(int x, int y, const char *s)
{
    canvas.canvas.text(&canvas.canvas, x, y, s);
}
void cv_fill(int x0, int y0, int x1, int y1, int c)
{
    canvas.canvas.fill_rect(&canvas.canvas, x0, y0, x1, y1, c);
}
void cv_clear(void)
{
    ui_canvas_clear(&canvas);
}
void cv_invert(int x0, int y0, int x1, int y1)
{
    canvas.canvas.invert_rect(&canvas.canvas, x0, y0, x1, y1);
}
void cv_frame(int x0, int y0, int x1, int y1, int c)
{
    canvas.canvas.frame_rect(&canvas.canvas, x0, y0, x1, y1, c);
}
int cv_text_width(const char *s)
{
    return canvas.canvas.text_width(&canvas.canvas, s);
}
void cv_text_in(int x, int y, int font, const char *s)
{
    canvas.canvas.text_in(&canvas.canvas, x, y, (dk_font)font, s);
}
int cv_text_width_in(int font, const char *s)
{
    return canvas.canvas.text_width_in(&canvas.canvas, (dk_font)font, s);
}

/* blit and glyph: what the firmware blit is given. */
static void r_blit(void *bm, const ui_canvas_bitmap *src, int32_t x, int32_t y_up)
{
    uint32_t i;
    (void)bm;
    add("B %d %d vptr %x %ux%u bands %u", (int)x, (int)y_up, (unsigned)src->vptr,
        (unsigned)src->width, (unsigned)src->height, (unsigned)src->bands);
    for (i = 0; i < src->width; i++)
        add(" %08x/%08x", (unsigned)src->pixels[i], (unsigned)src->mask[i]);
    add("\n");
}
void cv_blit_begin(void)
{
    cv_begin(1);
    fw.bitmap_vptr = 0xabcd;
    fw.blit = r_blit;
    ui_canvas_bind(&canvas, &fw);
}
void cv_blit(const uint32_t *columns, uint32_t w, uint32_t h, int x, int y)
{
    canvas.canvas.blit(&canvas.canvas, columns, w, h, x, y);
}
void cv_glyph(const dk_glyph *g, uint32_t frame, int x, int y)
{
    canvas.canvas.glyph(&canvas.canvas, g, frame, x, y);
}
