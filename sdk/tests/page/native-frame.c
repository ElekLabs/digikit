#include <assert.h>
#include <string.h>
#include "tests/fixtures/modules/native-page/src/module.c"
int32_t dk_param_find(const char *module, const char *id, dk_param_id *out)
{
    assert(!strcmp(module, "test/native-page") && !strcmp(id, "start"));
    *out = (dk_param_id){.module = 1, .item = 2};
    return DK_OK;
}
int32_t dk_param_get(dk_param_id p, uint32_t track, int32_t *value)
{
    assert(p.module == 1 && p.item == 2);
    *value = 5 << 8;
    return track == 3 ? DK_E_RANGE : DK_OK;
}
int32_t dk_machine_page_set_turn_scale(uint32_t slot, uint32_t raw_per_step)
{
    assert(slot == 0 && raw_per_step == 256);
    return DK_OK;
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
    assert(native_param_seen == DK_E_RANGE && native_events == 1 && zoom[3] == 2);
    f.track = 4;
    native_input(NULL, &e, &f);
    assert(native_param_seen == DK_OK);
    assert(status(0, 0, 0, 0, out) == sizeof(out));
    assert(out[28] == 0 && out[29] == 0 && out[30] == 0 && out[31] == DK_OK);
    return 0;
}
