/* Host fakes of the MODULES browser view's seam (runtime/apps/digikit-menu/src/browser_view.c): the view pool's three calls and a canvas that records what is drawn. The real model (Rust, `dkrt-menu-list`)
   and the real components run; runtime/platform/ui/host/tests/browser_view.rs presses keys and reads the recording. */
#include <stdint.h>
#include <string.h>
#include <dk/platform/ui.h>
#include <dk/platform/input_event.h>

enum { REC_MAX = 64, VIEW_W = 99, VIEW_H = 53 };

typedef struct rec_text {
    int32_t x, y;
    int font;
    char text[40];
} rec_text;

static struct {
    dk_canvas canvas; /* first, as a provider's state follows the canvas */
    rec_text text[REC_MAX];
    int texts, blits, fills;
} rec;

static struct {
    int open, fail, opens, closed;
    dk_ui_view_desc desc;
    dk_ui_view_input_fn *input;
} fv;

static void c_text_in(const dk_canvas *self, int32_t x, int32_t y, dk_font font, const char *s)
{
    (void)self;
    if (rec.texts < REC_MAX) {
        rec_text *t = &rec.text[rec.texts++];
        t->x = x;
        t->y = y;
        t->font = (int)font;
        strncpy(t->text, s, sizeof t->text - 1);
        t->text[sizeof t->text - 1] = 0;
    }
}
static void c_text(const dk_canvas *self, int32_t x, int32_t y, const char *s)
{
    c_text_in(self, x, y, DK_FONT_SMALL, s);
}
static void c_fill(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d, int32_t color)
{
    (void)self, (void)a, (void)b, (void)c, (void)d, (void)color;
    rec.fills++;
}
static void c_invert(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d)
{
    (void)self, (void)a, (void)b, (void)c, (void)d;
}
static void c_frame(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d,
                    int32_t color)
{
    (void)self, (void)a, (void)b, (void)c, (void)d, (void)color;
}
static int32_t c_width_in(const dk_canvas *self, dk_font font, const char *s)
{
    (void)self;
    return s ? (int32_t)strlen(s) * (font == DK_FONT_LARGE ? 8 : 5) : 0;
}
static int32_t c_width(const dk_canvas *self, const char *s)
{
    return c_width_in(self, DK_FONT_SMALL, s);
}
static void c_blit(const dk_canvas *self, const uint32_t *col, uint32_t w, uint32_t h, int32_t x,
                   int32_t y)
{
    (void)self, (void)col, (void)w, (void)h, (void)x, (void)y;
    rec.blits++; /* a glyph drawn through a box (`dk_canvas_sub`) arrives here, as the screen's provider gets it */
}
static void c_glyph(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x, int32_t y)
{
    (void)self, (void)g, (void)frame, (void)x, (void)y;
    rec.blits++;
}
static int32_t c_height_in(const dk_canvas *self, dk_font font)
{
    (void)self;
    return font == DK_FONT_LARGE ? 15 : 6;
}

dk_ui_view *dk_ui_view_open(dk_ui *ui, const dk_ui_view_desc *d)
{
    (void)ui;
    if (fv.fail || fv.open)
        return 0;
    fv.desc = *d;
    fv.input = 0;
    fv.open = 1;
    fv.opens++;
    return (dk_ui_view *)&fv;
}

void dk_ui_view_set_input(dk_ui_view *v, dk_ui_view_input_fn *input)
{
    (void)v;
    fv.input = input;
}

void dk_ui_view_close(dk_ui_view *v)
{
    (void)v;
    if (!fv.open)
        return;
    fv.open = 0;
    if (fv.desc.closed)
        fv.desc.closed(fv.desc.arg);
    fv.closed++;
}

void bf_reset(void)
{
    memset(&fv, 0, sizeof fv);
    memset(&rec, 0, sizeof rec);
}
void bf_fail_open(int on)
{
    fv.fail = on;
}
int bf_is_open(void)
{
    return fv.open;
}
int bf_opens(void)
{
    return fv.opens;
}
int bf_closed(void)
{
    return fv.closed;
}

/* The system closes the view (the module unloads, a stack unwind): the closed callback runs, `dk_ui_view_close` is not called. */
void bf_system_close(void)
{
    if (!fv.open)
        return;
    fv.open = 0;
    if (fv.desc.closed)
        fv.desc.closed(fv.desc.arg);
    fv.closed++;
}

/* A frame: the recording starts again and the view draws on it. */
void bf_draw(void)
{
    memset(&rec, 0, sizeof rec);
    rec.canvas = (dk_canvas){VIEW_W,  VIEW_H,    c_text,     c_fill, c_invert, c_frame,
                             c_width, c_text_in, c_width_in, c_blit, c_glyph,  c_height_in};
    if (fv.open)
        fv.desc.draw(fv.desc.arg, &rec.canvas);
}
int bf_texts(void)
{
    return rec.texts;
}
const char *bf_text(int i)
{
    return rec.text[i].text;
}
int bf_text_font(int i)
{
    return rec.text[i].font;
}
int bf_blits(void)
{
    return rec.blits;
}

int bf_key(uint32_t key, int pressed)
{
    dk_input_event e = {DK_INPUT_KEY, key, (uint32_t)pressed, 0, 0};
    return fv.open && fv.input ? fv.input(fv.desc.arg, &e) : -1;
}
int bf_turn(int32_t delta)
{
    dk_input_event e = {DK_INPUT_ENCODER, 0, 0, delta, 0};
    return fv.open && fv.input ? fv.input(fv.desc.arg, &e) : -1;
}
