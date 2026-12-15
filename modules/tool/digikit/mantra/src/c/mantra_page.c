/* mantra_page: see mantra_page.h. Layout for 128 x 64 in the stock font: one block of two rows for each driven track (a line of text, a row of the first 16 steps). `draw` runs for every
 * frame, so the page reads the lanes and the mask in force each time and follows the passes with no key. */
#include "mantra_page.h"

#include "generators/generators.h"
#include "lanes.h"
#include "mantra.h"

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

/* "T3 gravity D4" */
static void describe(char out[24], const lane *l)
{
    char number[11];
    uint32_t at = 0;
    out[at++] = 'T';
    put_number(number, l->track + 1u);
    for (const char *c = number; *c; ++c)
        out[at++] = *c;
    out[at++] = ' ';
    const generator *g = generators_find(l->generator);
    for (const char *c = g ? g->name : "?"; *c && at < 14; ++c)
        out[at++] = *c;
    out[at++] = ' ';
    out[at++] = 'D';
    put_number(number, l->params.density);
    for (const char *c = number; *c; ++c)
        out[at++] = *c;
    out[at] = 0;
}

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    canvas->fill_rect(canvas, 0, 0, (int32_t)canvas->width - 1, (int32_t)canvas->height - 1, 0);
    uint32_t tracks = (uint32_t)dk_device_track_count();
    int32_t y = 0;
    uint32_t shown = 0;
    for (uint32_t i = 0; i < LANES; ++i) {
        lane l = lanes_read(i, tracks);
        if (l.track == LANE_OFF || !(mantra_driven() >> l.track & 1u))
            continue;
        char text[24];
        describe(text, &l);
        canvas->text(canvas, MARGIN, y, text);
        uint8_t mask[GENERATOR_MASK_BYTES];
        mantra_mask(l.track, mask);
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
        canvas->text(canvas, MARGIN, 0, "NO LANE DRIVES A TRACK");
}

static int32_t key(void *arg, dk_key k, uint32_t flags)
{
    (void)arg;
    if ((flags & DK_UI_KEY_DOWN) && k == DK_KEY_NO)
        dk_ui_view_close(view);
    return 1;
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
