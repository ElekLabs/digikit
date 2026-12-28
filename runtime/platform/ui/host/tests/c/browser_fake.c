/* Host fakes of the MODULES browser view's seam (runtime/apps/digikit-menu/src/browser_view.c): the view pool's three calls and a canvas that records what is drawn. The real model (Rust, `dkrt-menu-list`)
   and the real components run; runtime/apps/digikit-menu/tests/host/tests/browser_view.rs presses keys and reads the recording. */
#include <stdint.h>
#include <string.h>
#include <dk/platform/ui.h>
#include <dk/platform/input_event.h>

enum { REC_MAX = 64, VIEW_W = 99, VIEW_H = 53, SCREEN_W = 128, SCREEN_H = 64 };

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

/* The view pool: a stack. DIGIKIT's root is under ABOUT, HEALTH, MEMORY and MODULES; the counts, the refusal and the deferred close are about the view a test drives, which is any other: MODULES' browser or a chooser. */
enum { VIEWS = 4 };
typedef struct fake_view {
    int open, closing;
    dk_ui_view_desc desc;
} fake_view;
static struct {
    int fail, opens, closed, defer;
    fake_view view[VIEWS];
    int depth;
} fv;

static fake_view *top_view(void)
{
    return fv.depth ? &fv.view[fv.depth - 1] : 0;
}

static int is_browser_id(const char *id)
{
    return strcmp(id, "digikit") && strcmp(id, "page");
}

static int is_browser(const fake_view *v)
{
    return v && is_browser_id(v->desc.id);
}

static fake_view *browser(void)
{
    for (int i = 0; i < fv.depth; i++)
        if (is_browser(&fv.view[i]))
            return &fv.view[i];
    return 0;
}

/* The view leaves the screen: the views above it move down and its `closed` runs. */
static void drop_view(fake_view *v)
{
    const fake_view gone = *v;
    const int at = (int)(v - fv.view);
    memmove(v, v + 1, (size_t)(fv.depth - at - 1) * sizeof *v);
    fv.depth--;
    if (is_browser(&gone))
        fv.closed++;
    if (gone.desc.closed)
        gone.desc.closed(gone.desc.arg);
}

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
    const int browser_open = is_browser_id(d->id);
    if ((browser_open && (fv.fail || browser())) || fv.depth == VIEWS)
        return 0;
    fake_view *v = &fv.view[fv.depth++];
    v->desc = *d;
    v->open = 1;
    v->closing = 0;
    if (browser_open)
        fv.opens++;
    return (dk_ui_view *)(uintptr_t)fv.depth;
}

static fake_view *view_of(dk_ui_view *handle)
{
    const uintptr_t at = (uintptr_t)handle;
    return at && at <= (uintptr_t)fv.depth ? &fv.view[at - 1] : 0;
}

void dk_ui_view_close(dk_ui_view *handle)
{
    fake_view *v = view_of(handle);
    if (!v)
        return;
    if (fv.defer && is_browser(v)) {
        v->closing = 1;
        return;
    }
    drop_view(v);
}

void bf_reset(void)
{
    while (fv.depth)
        drop_view(&fv.view[fv.depth - 1]);
    memset(&fv, 0, sizeof fv);
    memset(&rec, 0, sizeof rec);
}
void bf_fail_open(int on)
{
    fv.fail = on;
}
/* 1 while the MODULES browser view is open. */
int bf_is_open(void)
{
    return browser() != 0;
}
/* The views open, and the id of the top one. */
int bf_views(void)
{
    return fv.depth;
}
const char *bf_top(void)
{
    return top_view() ? top_view()->desc.id : "";
}
int bf_opens(void)
{
    return fv.opens;
}
int bf_closed(void)
{
    return fv.closed;
}
void bf_defer_close(int on)
{
    fv.defer = on;
}
/* The view that a close asked for leaves the screen. */
void bf_gone(void)
{
    fake_view *v = browser();
    if (v && v->closing)
        drop_view(v);
}
void bf_send(uint32_t control, uint32_t flags)
{
    dk_input_event e = {.kind = DK_INPUT_KEY, .control = control, .flags = flags};
    fake_view *v = top_view();
    if (v && !v->closing && v->desc.input)
        v->desc.input(v->desc.arg, &e);
}
/* 1 when a draw of the last frame holds `text`. */
int bf_drew(const char *text)
{
    for (int i = 0; i < rec.texts; i++)
        if (strstr(rec.text[i].text, text))
            return 1;
    return 0;
}

/* The system closes the view (the module unloads, a stack unwind): the closed callback runs, `dk_ui_view_close` is not called. */
void bf_system_close(void)
{
    fake_view *v = browser();
    if (v)
        drop_view(v);
}

/* A frame: the recording starts again and the view draws on it. */
void bf_draw(void)
{
    memset(&rec, 0, sizeof rec);
    /* the menu's pages are read on a whole screen; a view a test drives keeps the small canvas that shows what is cut */
    const int screen = top_view() && !is_browser(top_view());
    rec.canvas = (dk_canvas){screen ? SCREEN_W : VIEW_W,
                             screen ? SCREEN_H : VIEW_H,
                             c_text,
                             c_fill,
                             c_invert,
                             c_frame,
                             c_width,
                             c_text_in,
                             c_width_in,
                             c_blit,
                             c_glyph,
                             c_height_in};
    if (top_view())
        top_view()->desc.draw(top_view()->desc.arg, &rec.canvas);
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
    dk_input_event e = {DK_INPUT_KEY, key, pressed ? DK_INPUT_FLAG_DOWN : DK_INPUT_FLAG_TAP, 0, 0};
    fake_view *v = top_view();
    return v && v->desc.input ? v->desc.input(v->desc.arg, &e) : -1;
}
int bf_turn(int32_t delta)
{
    dk_input_event e = {DK_INPUT_ENCODER, DK_INPUT_ENCODER_LEVEL, 0, delta, 0};
    fake_view *v = top_view();
    return v && v->desc.input ? v->desc.input(v->desc.arg, &e) : -1;
}
