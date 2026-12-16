/* The canvas contract's driver (canvas.contract.test.txt): one set of calls, `sd_*`, that draws on the current canvas, which is the root canvas of a provider or the innermost of the
   boxes `dk_canvas_sub` (<dk/platform/sub_canvas.h>) made from it. Each provider's conformance test links this file and hands it its own root, so a box runs through the
   one SDK implementation over every provider, and the same calls with no box (depth 0) are the provider's own. */
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

enum { DEPTH = 8 };
static const dk_canvas *root;
static dk_sub_canvas boxes[DEPTH];
static int depth;

static const dk_canvas *cur(void)
{
    return depth ? &boxes[depth - 1].canvas : root;
}

void sd_begin(const dk_canvas *provider_root)
{
    root = provider_root;
    depth = 0;
}
void sd_sub(int x, int y, int w, int h)
{
    boxes[depth] = dk_canvas_sub(cur(), x, y, w, h);
    depth++;
}
void sd_end_sub(void)
{
    depth--;
}
void sd_fill(int x0, int y0, int x1, int y1, int color)
{
    cur()->fill_rect(cur(), x0, y0, x1, y1, color);
}
void sd_invert(int x0, int y0, int x1, int y1)
{
    cur()->invert_rect(cur(), x0, y0, x1, y1);
}
void sd_frame(int x0, int y0, int x1, int y1, int color)
{
    cur()->frame_rect(cur(), x0, y0, x1, y1, color);
}
void sd_text(int x, int y, const char *s)
{
    cur()->text(cur(), x, y, s);
}
void sd_text_in(int x, int y, int font, const char *s)
{
    cur()->text_in(cur(), x, y, (dk_font)font, s);
}
int sd_text_width_in(int font, const char *s)
{
    return cur()->text_width_in(cur(), (dk_font)font, s);
}
int sd_text_height_in(int font)
{
    return cur()->text_height_in(cur(), (dk_font)font);
}
void sd_blit(const uint32_t *columns, uint32_t w, uint32_t h, int x, int y)
{
    cur()->blit(cur(), columns, w, h, x, y);
}
void sd_glyph(uint32_t w, uint32_t h, uint32_t frames, uint32_t frame, int x, int y,
              const uint32_t *columns)
{
    dk_glyph g = {.w = (uint8_t)w,
                  .h = (uint8_t)h,
                  .kind = DK_GLYPH_KIND_STATIC,
                  .frame_count = (uint16_t)frames,
                  .frames = columns};
    cur()->glyph(cur(), &g, frame, x, y);
}
