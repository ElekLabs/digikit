#include <assert.h>
#include <string.h>
#include "tests/fixtures/modules/native-page/src/module.c"
/* init is not run here: the builder imports only have to link */
dk_machine *dk_machine_add(dk_module_ctx *c, uint32_t i, const char *n, const char *s)
{
    (void)c;
    (void)i;
    (void)n;
    (void)s;
    return 0;
}
dk_page *dk_machine_add_page(dk_machine *m, const char *n, const char *s)
{
    (void)m;
    (void)n;
    (void)s;
    return 0;
}
dk_param *dk_machine_page_add_param(dk_page *p, const char *n, const char *s, uint32_t d)
{
    (void)p;
    (void)n;
    (void)s;
    (void)d;
    return 0;
}
void dk_machine_page_set_canvas(dk_page *p, uint32_t f, dk_page_draw_fn *d, dk_page_input_fn *e,
                                void *a)
{
    (void)p;
    (void)f;
    (void)d;
    (void)e;
    (void)a;
}
void dk_machine_page_bind(dk_page *p, dk_param *q, uint32_t s)
{
    (void)p;
    (void)q;
    (void)s;
}
void dk_machine_page_bind_local(dk_page *p, uint32_t l, uint32_t s)
{
    (void)p;
    (void)l;
    (void)s;
}
int32_t dk_machine_param_get(uint32_t t, uint32_t w)
{
    (void)w;
    return t == 3 ? -0x10001 : 77;
}
int32_t dk_host_register(uint32_t a, uint32_t b, dk_host_cmd_fn *f)
{
    (void)a;
    (void)b;
    (void)f;
    return 0;
}
static void text(const dk_canvas *self, int32_t x, int32_t y, const char *s)
{
    (void)self;
    (void)x;
    (void)y;
    (void)s;
}
static void rect(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d, int32_t color)
{
    (void)self;
    (void)a;
    (void)b;
    (void)c;
    (void)d;
    (void)color;
}
static const dk_glyph *glyph_seen;
static uint32_t glyph_frame_seen;
static int32_t glyph_x_seen, glyph_y_seen;
static void glyph(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x, int32_t y)
{
    (void)self;
    glyph_seen = g;
    glyph_frame_seen = frame;
    glyph_x_seen = x;
    glyph_y_seen = y;
}
int main(void)
{
    dk_canvas canvas = {.width = 99, .height = 53, .text = text, .fill_rect = rect, .glyph = glyph};
    dk_page_state f = {
        .version = 1, .size = sizeof(f), .track = 0, .params = {[7] = 112 << 8}, .level = 12345};
    native_draw(NULL, &canvas, &f);
    assert(native_draws == 1 && native_end_seen == 112 << 8 && native_level_seen == 12345);
    f.params[7] = 122 << 8;
    native_draw(NULL, &canvas, &f);
    assert(native_end_seen == 122 << 8 && native_level_seen == 12345 && f.level == 12345);
    assert(glyph_seen && glyph_frame_seen == 1 && glyph_x_seen == 80 && glyph_y_seen == 0 &&
           glyph_seen->w == 9);
    f.level = 0;
    native_draw(NULL, &canvas, &f);
    assert(glyph_frame_seen == 0);
    f.level = 6789;
    native_draw(NULL, &canvas, &f);
    assert(native_end_seen == 122 << 8 && native_level_seen == 6789);
    uint8_t out[32];
    assert(status(0, 0, 0, 0, out) == sizeof(out));
    assert(out[24] == 0 && out[25] == 0 && out[26] == (6789 >> 8) && out[27] == (6789 & 255));
    f.size = offsetof(dk_page_state, level);
    native_draw(NULL, &canvas, &f);
    assert(native_draws == 4);
    f.size = sizeof(f);
    f.track = 16;
    native_draw(NULL, &canvas, &f);
    assert(native_draws == 4);
    /* the turn callback calls the service and keeps its answer */
    dk_input_event e = {.kind = DK_INPUT_ENCODER, .control = 0, .delta = 2};
    f.size = sizeof(f);
    f.track = 3;
    native_input(NULL, &e, &f);
    assert(native_param_seen == -0x10001 && native_events == 1 && zoom[3] == 2);
    f.track = 4;
    native_input(NULL, &e, &f);
    assert(native_param_seen == 77);
    assert(status(0, 0, 0, 0, out) == sizeof(out));
    assert(out[28] == 0 && out[29] == 0 && out[30] == 0 && out[31] == 77);
    return 0;
}
