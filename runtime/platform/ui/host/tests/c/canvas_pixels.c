/* The canvas contract on the tool-screen provider (src/canvas_map.h, the code core/ui links): a fake of the firmware's drawing calls that keeps the pixels of a 99 x 53
   screen, driven by canvas_conformance.rs with the cases of sdk/tests/canvas/canvas.contract.test.txt. The fake follows the firmware's conventions, which the provider converts to:
   rows counted from the screen bottom, a blit source with row k from the bottom in bit 31 - k, and the stock text routine's cutting (the fake font is in the cases file). */
#include <stdint.h>
#include <string.h>
#include "../../../src/canvas_map.h"

void sd_begin(const dk_canvas *root); /* sdk/tests/canvas/sub_driver.c */

enum { W = 99, H = 53 };
static uint8_t px[H][W];
static ui_canvas canvas;
static ui_canvas_fw fw;

static void set_from_bottom(int32_t x, int32_t y_up, int v)
{
    if (x >= 0 && x < W && y_up >= 0 && y_up < H)
        px[H - 1 - y_up][x] = (uint8_t)v;
}

static void f_text(void *bm, int32_t font, int32_t x, int32_t y_up, const char *s)
{
    int32_t h = font ? 15 : 6, box = font ? 7 : 4, adv = font ? 8 : 5;
    (void)bm;
    for (int32_t i = 0; s[i]; i++) {
        int32_t at = x + adv * i;
        if (at < 0 || at + box > W)
            continue;
        for (int32_t r = 0; r < h; r++)
            for (int32_t c = 0; c < box; c++)
                set_from_bottom(at + c, y_up + r, 1);
    }
}
static void f_fill(void *bm, int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t color)
{
    (void)bm;
    for (int32_t y = y0; y <= y1; y++)
        for (int32_t x = x0; x <= x1; x++)
            set_from_bottom(x, y, color != 0);
}
static void f_invert(void *bm, int32_t x0, int32_t y0, int32_t x1, int32_t y1)
{
    (void)bm;
    for (int32_t y = y0; y <= y1; y++)
        for (int32_t x = x0; x <= x1; x++)
            if (x >= 0 && x < W && y >= 0 && y < H)
                px[H - 1 - y][x] ^= 1;
}
static int32_t f_width(int32_t font, const char *s)
{
    return (int32_t)strlen(s) * (font ? 8 : 5);
}
static void f_blit(void *bm, const ui_canvas_bitmap *src, int32_t x, int32_t y_up)
{
    (void)bm;
    for (uint32_t i = 0; i < src->width; i++)
        for (int k = 0; k < 32; k++)
            if (src->mask[i] >> (31 - k) & 1)
                set_from_bottom(x + (int32_t)i, y_up + k, (src->pixels[i] >> (31 - k)) & 1);
}

void cp_begin(void)
{
    memset(px, 0, sizeof px);
    fw = (ui_canvas_fw){0};
    fw.width = W;
    fw.height = H;
    fw.font_h[0] = 6;
    fw.font_h[1] = 15;
    fw.rect_from_bottom = 1;
    fw.text = f_text;
    fw.fill = f_fill;
    fw.invert = f_invert;
    fw.text_width = f_width;
    fw.blit = f_blit;
    ui_canvas_bind(&canvas, &fw);
    sd_begin(&canvas.canvas);
}
int cp_pixel(int x, int y)
{
    return px[y][x];
}
