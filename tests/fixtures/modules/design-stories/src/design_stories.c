/* test/design-stories: the stories of sdk/stories (packages/dkstories) drawn on the real dk_canvas of a full-screen view.
 *
 * The stories are the C sources of the host runner (listed in module.toml): one source, no copy. A story draws on a canvas of the page's size (99 x 53); the host
 * golden has it at (25, 11) on the screen with the rest dark, so this view does the same: it clears the screen, draws the story through a box of the view's canvas
 * (`dk_canvas_sub`), and writes "n/N name" in the strip above the page (rows 0 to 7, which the page rectangle does not cover). A recording canvas over the box notes the
 * text boxes of the story, because the device draws text with the firmware font and the golden with ours: the device test compares the pixels outside those boxes.
 *
 * Keys: RIGHT and DOWN go to the next story, LEFT and UP to the previous one (they wrap), NO closes the view. An encoder turn steps the stories too
 * (clockwise forward), through `dk_ui_view_set_input`. SETTINGS has the row STORIES that opens it.
 *
 *   0x0f  no body: report; reply, big-endian words: 0 index of the story shown, 4 story count, 8 draws of the view, 12 1 while the view is open,
 *         16 the box count of the story shown, or 0xffffffff while its boxes are not recorded yet; 20 the name of the story (32 bytes, NUL padded);
 *         52 the boxes, 16 bytes each: x, y, w, h in the story's canvas (words)
 *   0x0f  one body byte N: show story N (the view must be open). (The number is a fixture command of sdk.toml [protocol.ranges] `ui_views_test`: the fixtures that
 *         use it are never loaded together.)
 */
#include <stdint.h>
#include <dk/core/bytes.h>
#include <dk/core/module.h>
#include <dk/platform/host.h>
#include <dk/platform/input_event.h>
#include <dk/platform/sub_canvas.h>
#include <dk/platform/ui.h>
#include <dk_glyphs.h>
#include "../../../../../sdk/stories/stories.h"

enum { PAGE_W = 99, PAGE_H = 53, ORIGIN_X = 25, ORIGIN_Y = 11, MAX_BOXES = 24, NAME_BYTES = 32 };

typedef struct box {
    int32_t x, y, w, h;
} box;

static dk_ui *ui;
static dk_ui_view *view;
static volatile uint32_t shown; /* the story on screen */
static volatile uint32_t draws;
static volatile uint32_t boxes_for =
    0xffffffffu; /* the story `boxes` belong to; written last, after the boxes */
static volatile uint32_t box_count;
static uint32_t recording; /* the story being drawn */
static box boxes[MAX_BOXES];

/* The glyphs of the stories by id: the digikit set's glyphs, compiled into this module for the names spelled here (a module links only the glyphs its sources name, so a row per glyph the stories draw; tools/nx/check-stories.mjs fails a story glyph with no row). */
const dk_glyph *dk_story_glyph(const char *id)
{
    static const struct {
        const char *id;
        const dk_glyph *glyph;
    } table[] = {
        {"env/ad", &dk_glyph_env_ad},
        {"env/adsr", &dk_glyph_env_adsr},
        {"env/ar", &dk_glyph_env_ar},
        {"env/curve", &dk_glyph_env_curve},
        {"env/decay", &dk_glyph_env_decay},
        {"filter/cutoff", &dk_glyph_filter_cutoff},
        {"fx/mix", &dk_glyph_fx_mix},
        {"lfo/absn", &dk_glyph_lfo_absn},
        {"lfo/duck", &dk_glyph_lfo_duck},
        {"lfo/hsin", &dk_glyph_lfo_hsin},
        {"lfo/puls", &dk_glyph_lfo_puls},
        {"nav/enter", &dk_glyph_nav_enter},
        {"play/slot", &dk_glyph_play_slot},
        {"play/zoom", &dk_glyph_play_zoom},
        {"status/busy", &dk_glyph_status_busy},
        {"status/health", &dk_glyph_status_health},
        {"status/load", &dk_glyph_status_load},
        {"status/progress", &dk_glyph_status_progress},
        {"tone/drive", &dk_glyph_tone_drive},
        {"wave/saw", &dk_glyph_wave_saw},
        {"wave/sine", &dk_glyph_wave_sine},
        {"wave/square", &dk_glyph_wave_square},
        {"wave/tri", &dk_glyph_wave_tri},
        {"widget/fader", &dk_glyph_widget_fader},
        {"widget/knob", &dk_glyph_widget_knob},
        {"widget/knob-bipolar", &dk_glyph_widget_knob_bipolar},
        {"widget/led", &dk_glyph_widget_led},
        {"widget/switch", &dk_glyph_widget_switch},
        {"widget/tune", &dk_glyph_widget_tune},
    };
    for (unsigned i = 0; i < sizeof table / sizeof table[0]; i++) {
        const char *a = table[i].id;
        const char *b = id;
        while (*a && *a == *b) {
            a++;
            b++;
        }
        if (*a == *b)
            return table[i].glyph;
    }
    return 0;
}

static void note(int32_t x, int32_t y, int32_t w, int32_t h)
{
    if (boxes_for == recording || box_count >= MAX_BOXES)
        return; /* recorded once per story */
    boxes[box_count].x = x;
    boxes[box_count].y = y;
    boxes[box_count].w = w;
    boxes[box_count].h = h;
    box_count++;
}

/* The recording canvas: it forwards every call to the box (`dk_canvas_sub` of the view's canvas, which moves the story to the place of the page and cuts it to the page)
 * and notes the text boxes the story draws. A canvas of its own over the box: `dk_canvas` embedded first, the box its state. */
typedef struct recorder {
    dk_canvas canvas;
    const dk_canvas *box;
} recorder;

static void rec_text(const dk_canvas *self, int32_t x, int32_t y, const char *t)
{
    const dk_canvas *box = ((const recorder *)self)->box;
    note(x, y, box->text_width(box, t), 8);
    box->text(box, x, y, t);
}
static void rec_fill_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                          int32_t color)
{
    const dk_canvas *box = ((const recorder *)self)->box;
    box->fill_rect(box, x0, y0, x1, y1, color);
}
static void rec_invert_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1)
{
    const dk_canvas *box = ((const recorder *)self)->box;
    box->invert_rect(box, x0, y0, x1, y1);
}
static void rec_frame_rect(const dk_canvas *self, int32_t x0, int32_t y0, int32_t x1, int32_t y1,
                           int32_t color)
{
    const dk_canvas *box = ((const recorder *)self)->box;
    box->frame_rect(box, x0, y0, x1, y1, color);
}
static int32_t rec_text_width(const dk_canvas *self, const char *t)
{
    const dk_canvas *box = ((const recorder *)self)->box;
    return box->text_width(box, t);
}
static void rec_text_in(const dk_canvas *self, int32_t x, int32_t y, dk_font font, const char *t)
{
    const dk_canvas *box = ((const recorder *)self)->box;
    note(x, y, box->text_width_in(box, font, t), font == DK_FONT_LARGE ? 15 : 8);
    box->text_in(box, x, y, font, t);
}
static int32_t rec_text_width_in(const dk_canvas *self, dk_font font, const char *t)
{
    const dk_canvas *box = ((const recorder *)self)->box;
    return box->text_width_in(box, font, t);
}
static void rec_blit(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h,
                     int32_t x, int32_t y)
{
    const dk_canvas *box = ((const recorder *)self)->box;
    box->blit(box, columns, w, h, x, y);
}
static void rec_glyph(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x,
                      int32_t y)
{
    const dk_canvas *box = ((const recorder *)self)->box;
    box->glyph(box, g, frame, x, y);
}
static int32_t rec_text_height_in(const dk_canvas *self, dk_font font)
{
    const dk_canvas *box = ((const recorder *)self)->box;
    return box->text_height_in(box, font);
}

static void put_number(char *out, uint32_t n)
{
    char digits[10];
    int k = 0;
    do {
        digits[k++] = (char)('0' + n % 10);
        n /= 10;
    } while (n);
    while (k)
        *out++ = digits[--k];
    *out = 0;
}

static void draw(void *arg, const dk_canvas *c)
{
    unsigned count;
    const dk_story *all = dk_story_contracts(&count);
    uint32_t index = shown;
    (void)arg;
    if (index >= count)
        return;
    dk_sub_canvas page = dk_canvas_sub(c, ORIGIN_X, ORIGIN_Y, PAGE_W, PAGE_H);
    recorder rec = {{PAGE_W,
                     PAGE_H,
                     rec_text,
                     rec_fill_rect,
                     rec_invert_rect,
                     rec_frame_rect,
                     rec_text_width,
                     rec_text_in,
                     rec_text_width_in,
                     rec_blit,
                     rec_glyph,
                     rec_text_height_in},
                    &page.canvas};
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    recording = index;
    if (boxes_for != index)
        box_count = 0;
    all[index].draw(&rec.canvas);
    boxes_for = index;
    {
        char label[48];
        char *p = label;
        const char *name = all[index].name;
        put_number(p, index + 1);
        while (*p)
            p++;
        *p++ = '/';
        put_number(p, count);
        while (*p)
            p++;
        *p++ = ' ';
        for (unsigned i = 0; name[i] && p < label + sizeof label - 1; i++)
            *p++ = name[i];
        *p = 0;
        c->text(c, 0, 0, label);
    }
    draws++;
}

static void step(int delta)
{
    unsigned count;
    (void)dk_story_contracts(&count);
    shown = (shown + (uint32_t)(delta + (int)count)) % count;
}

static int32_t key(dk_key k, uint32_t pressed)
{
    if (!pressed)
        return 1;
    if (k == DK_KEY_RIGHT || k == DK_KEY_DOWN)
        step(1);
    else if (k == DK_KEY_LEFT || k == DK_KEY_UP)
        step(-1);
    else if (k == DK_KEY_NO)
        dk_ui_view_close(view);
    else
        return 0;
    return 1;
}

/* Keys and encoder turns come through the one input callback: a turn steps the stories like RIGHT (clockwise) and LEFT. */
static int32_t input(void *arg, const dk_input_event *e)
{
    (void)arg;
    if (e->kind == DK_INPUT_ENCODER) {
        if (e->delta)
            step(e->delta > 0 ? 1 : -1);
        return 1;
    }
    return key((dk_key)e->control, e->pressed);
}

static void closed(void *arg)
{
    (void)arg;
    view = 0;
}

static const dk_ui_view_desc desc = {
    .flags = 0, .draw = draw, .key = 0, .closed = closed, .arg = 0};

static void open_view(void *arg)
{
    (void)arg;
    if (!view)
        view = dk_ui_view_open(ui, &desc);
    if (view)
        dk_ui_view_set_input(view, input);
}

static int32_t command(uint32_t cmd, uint32_t seq, const void *request, uint32_t len, void *reply)
{
    uint8_t *out = reply;
    unsigned count;
    const dk_story *all = dk_story_contracts(&count);
    (void)seq;
    if (cmd != 0x0f)
        return -50;
    if (len == 1) {
        uint32_t n = ((const uint8_t *)request)[0];
        if (n >= count)
            return -50;
        shown = n;
        return 0;
    }
    if (len != 0)
        return -50;
    uint32_t index = shown;
    uint32_t ready = boxes_for == index;
    dk_bytes_put32(out + 0, index);
    dk_bytes_put32(out + 4, count);
    dk_bytes_put32(out + 8, draws);
    dk_bytes_put32(out + 12, view != 0);
    dk_bytes_put32(out + 16, ready ? box_count : 0xffffffffu);
    for (uint32_t i = 0; i < NAME_BYTES; i++)
        out[20 + i] = 0;
    for (uint32_t i = 0; i < NAME_BYTES - 1 && index < count && all[index].name[i]; i++)
        out[20 + i] = (uint8_t)all[index].name[i];
    uint32_t n = ready ? box_count : 0;
    for (uint32_t i = 0; i < n; i++) {
        dk_bytes_put32(out + 52 + i * 16 + 0, (uint32_t)boxes[i].x);
        dk_bytes_put32(out + 52 + i * 16 + 4, (uint32_t)boxes[i].y);
        dk_bytes_put32(out + 52 + i * 16 + 8, (uint32_t)boxes[i].w);
        dk_bytes_put32(out + 52 + i * 16 + 12, (uint32_t)boxes[i].h);
    }
    return (int32_t)(52 + n * 16);
}

static int32_t init(dk_module_ctx *ctx)
{
    int32_t r = dk_ui_open(ctx, &ui);
    if (r != DK_OK)
        return r;
    r = dk_ui_settings_row(ui, "STORIES", open_view, 0);
    if (r != DK_OK)
        return r;
    dk_host_register(0x0f, 1, command);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
