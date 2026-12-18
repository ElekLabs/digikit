/* mantra_page: see mantra_page.h. Layout for 128 x 64 in the stock font: for each driven track a block of two
 * rows, a line of text and the first 16 steps. `draw` runs for every frame, so the page reads the settings
 * and the mask in force each time and follows the passes with no key. */
#include "mantra_page.h"

#include "generators.h"
#include "mantra.h"
#include "track_settings.h"

#define MARGIN 2
#define BLOCK_H 15
#define TEXT_H 6
#define CELL_W 7
#define CELL_H 6
#define SHOWN_STEPS 16u

static dk_ui *ui;
static dk_ui_view *view;

static void put_number(char *out, uint32_t value)
{
    char digits[11];
    uint32_t n = 0;
    do {
        digits[n++] = (char)('0' + value % 10u);
        value /= 10u;
    } while (value > 0 && n < sizeof digits);
    while (n > 0)
        *out++ = digits[--n];
    *out = 0;
}

/* "T3 gravity D4": the track, the generator and the first parameter's initial with its value. */
static void describe(char out[24], uint32_t track, const track_setting *s)
{
    char number[11];
    uint32_t at = 0;
    out[at++] = 'T';
    put_number(number, track + 1u);
    for (const char *c = number; *c; ++c)
        out[at++] = *c;
    out[at++] = ' ';
    for (const char *c = s->generator->name; *c && at < 14; ++c)
        out[at++] = *c;
    if (s->generator->param_count > 0) {
        const char initial = s->generator->params[0].name[0];
        out[at++] = ' ';
        out[at++] = (char)(initial >= 'a' && initial <= 'z' ? initial - 'a' + 'A' : initial);
        put_number(number, (uint32_t)s->values[0]);
        for (const char *c = number; *c; ++c)
            out[at++] = *c;
    }
    out[at] = 0;
}

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    canvas->fill_rect(canvas, 0, 0, (int32_t)canvas->width - 1, (int32_t)canvas->height - 1, 0);
    int32_t y = 0;
    uint32_t shown = 0;
    for (uint32_t track = 0; track < mantra_track_count(); ++track) {
        track_setting s;
        if (!(mantra_driven() >> track & 1u))
            continue;
        track_settings_read(track, &s);
        if (!s.generator)
            continue; /* turned to a generator this build lacks since the last sync: the next one releases it */
        char text[24];
        describe(text, track, &s);
        canvas->text(canvas, MARGIN, y, text);
        uint8_t mask[GENERATOR_MASK_BYTES];
        mantra_mask(track, mask);
        for (uint32_t s = 0; s < SHOWN_STEPS; ++s) {
            int32_t x = MARGIN + (int32_t)(s * CELL_W);
            int32_t top = y + TEXT_H + 1;
            if ((mask[s >> 3] >> (s & 7)) & 1u)
                canvas->fill_rect(canvas, x, top, x + CELL_W - 2, top + CELL_H - 2, 1);
            else
                canvas->frame_rect(canvas, x, top, x + CELL_W - 2, top + CELL_H - 2, 1);
        }
        y += BLOCK_H;
        ++shown;
    }
    if (shown == 0)
        canvas->text(canvas, MARGIN, 0, "NO TRACK IS DRIVEN");
}

static int32_t key(void *arg, dk_key k, uint32_t flags)
{
    (void)arg;
    if ((flags & DK_UI_KEY_DOWN) && k == DK_KEY_NO)
        dk_ui_view_close(view);
    return k == DK_KEY_NO; /* the other keys go to the pool's key default */
}

static void closed(void *arg)
{
    (void)arg;
    view = 0;
}

void mantra_page_init(dk_ui *ui_handle)
{
    ui = ui_handle;
    view = 0;
}

void mantra_page_open(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    if (!ui)
        return;
    if (view) {
        dk_ui_view_close(view);
        return;
    }
    const dk_ui_view_desc desc = {.draw = draw, .key = key, .closed = closed};
    view = dk_ui_view_open(ui, &desc);
}
