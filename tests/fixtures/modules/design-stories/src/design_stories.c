/* test/design-stories: the stories of sdk/stories (packages/dkstories) drawn on the real dk_canvas of a full-screen view.
 *
 * The stories are the C sources of the host runner (listed in module.toml): one source, no copy. A story draws on a canvas of the page's size (99 x 53); the host
 * golden has it at (25, 11) on the screen with the rest dark, so this view does the same: it clears the screen, draws the story through a translated canvas
 * (SUB below), and writes "n/N name" in the strip above the page (rows 0 to 7, which the page rectangle does not cover). The translated canvas also records the
 * text boxes of the story, because the device draws text with the firmware font and the golden with ours: the device test compares the pixels outside those boxes.
 *
 * Keys: RIGHT and DOWN go to the next story, LEFT and UP to the previous one (they wrap), NO closes the view. SETTINGS has the row STORIES that opens it.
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
static const dk_canvas *real; /* the canvas of the view, valid during draw */
static dk_canvas sub;

/* The glyphs of the stories by id: the digikit set's glyphs, compiled into this module for the names spelled here (a module links only the glyphs its sources name, so a row per glyph the stories draw; tools/nx/check-stories.mjs fails a story glyph with no row). */
const dk_glyph *dk_story_glyph(const char *id)
{
    static const struct {
        const char *id;
        const dk_glyph *glyph;
    } table[] = {
        {"widget/knob", &dk_glyph_widget_knob},
        {"widget/knob-bipolar", &dk_glyph_widget_knob_bipolar},
        {"widget/fader", &dk_glyph_widget_fader},
        {"widget/switch", &dk_glyph_widget_switch},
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

/* The translated canvas: every call goes to the view's canvas, moved to the place of the page. */
static void sub_text(int32_t x, int32_t y, const char *t)
{
    note(x, y, real->text_width(t), 8);
    real->text(x + ORIGIN_X, y + ORIGIN_Y, t);
}
static void sub_fill_rect(int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t color)
{
    real->fill_rect(x0 + ORIGIN_X, y0 + ORIGIN_Y, x1 + ORIGIN_X, y1 + ORIGIN_Y, color);
}
static void sub_invert_rect(int32_t x0, int32_t y0, int32_t x1, int32_t y1)
{
    real->invert_rect(x0 + ORIGIN_X, y0 + ORIGIN_Y, x1 + ORIGIN_X, y1 + ORIGIN_Y);
}
static void sub_frame_rect(int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t color)
{
    real->frame_rect(x0 + ORIGIN_X, y0 + ORIGIN_Y, x1 + ORIGIN_X, y1 + ORIGIN_Y, color);
}
static int32_t sub_text_width(const char *t)
{
    return real->text_width(t);
}
static void sub_text_in(int32_t x, int32_t y, dk_font font, const char *t)
{
    note(x, y, real->text_width_in(font, t), font == DK_FONT_LARGE ? 15 : 8);
    real->text_in(x + ORIGIN_X, y + ORIGIN_Y, font, t);
}
static int32_t sub_text_width_in(dk_font font, const char *t)
{
    return real->text_width_in(font, t);
}
static void sub_blit(const uint32_t *columns, uint32_t w, uint32_t h, int32_t x, int32_t y)
{
    real->blit(columns, w, h, x + ORIGIN_X, y + ORIGIN_Y);
}
static void sub_glyph(const dk_glyph *g, uint32_t frame, int32_t x, int32_t y)
{
    real->glyph(g, frame, x + ORIGIN_X, y + ORIGIN_Y);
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
    real = c;
    c->fill_rect(0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    sub.width = PAGE_W;
    sub.height = PAGE_H;
    sub.text = sub_text;
    sub.fill_rect = sub_fill_rect;
    sub.invert_rect = sub_invert_rect;
    sub.frame_rect = sub_frame_rect;
    sub.text_width = sub_text_width;
    sub.text_in = sub_text_in;
    sub.text_width_in = sub_text_width_in;
    sub.blit = sub_blit;
    sub.glyph = sub_glyph;
    recording = index;
    if (boxes_for != index)
        box_count = 0;
    all[index].draw(&sub);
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
        c->text(0, 0, label);
    }
    draws++;
}

static void step(int delta)
{
    unsigned count;
    (void)dk_story_contracts(&count);
    shown = (shown + (uint32_t)(delta + (int)count)) % count;
}

static int32_t key(void *arg, dk_key k, uint32_t flags)
{
    (void)arg;
    if (!(flags & DK_UI_KEY_DOWN))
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

static void closed(void *arg)
{
    (void)arg;
    view = 0;
}

static const dk_ui_view_desc desc = {
    .flags = 0, .draw = draw, .key = key, .closed = closed, .arg = 0};

static void open_view(void *arg)
{
    (void)arg;
    if (!view)
        view = dk_ui_view_open(ui, &desc);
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
