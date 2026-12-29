/* test/ui-views: a content module that uses the module screens of core/ui (<dk/platform/ui.h>).
 *
 * init:  opens core/ui, adds two SETTINGS rows (dk_ui_settings_row) and registers the report command.
 * row 1: opens a full-screen view: a frame, a line of text and a glyph (dk_canvas `glyph`, at x 100, y 4), drawn on every frame. It takes its keys AND encoder turns through one
 *        `input` callback of its desc (a `dk_input_event` each): YES opens the stock text input (title NAME, start text AB, 8 characters); NO closes the view;
 *        LEFT is used and does nothing (its press, repeats and release come to the view); any other key is not used. The callback keeps the last encoder turn and the last key event it was given, and the
 *        last 8 key events as (control, flags) words.
 * row 2: opens an overlay (a filled box with text). An overlay gets no keys: the command 0x0f with a body byte asks `tick` (the UI task) to close it.
 *
 *   0x0f  with no body: report; reply, big-endian words:
 *           0  result of the first dk_ui_settings_row   4  result of the second          8  1 while the full-screen view is open   12  1 while the overlay is open
 *          16  draws of the full-screen view           20  draws of the overlay          24  `closed` calls of the full-screen view   28  `closed` calls of the overlay
 *          32  `done` calls of the text input          36  key events that were presses of the full-screen view   40  the text that `done` got last (16 bytes, NUL padded)
 *          56  encoder events of the full-screen view   60  control of the last one (0 = A)   64  its delta (signed)   68  its coarse flag
 *          72  the last key event: control (a dk_key)   76  its `flags` (DK_INPUT_FLAG_*)   80  key events of the full-screen view (presses and releases)
 *          84  the selected track from 0 (dk_selected_track, read on every UI pass; -2 without a project)
 *          88  the last 8 key events, oldest first, 0 where there are fewer: (control << 8) | flags   120  `flags` of the last encoder event
 *   0x0f  with one body byte 1: close the overlay (tick does it)
 */
#include <dk/core/bytes.h>
#include <dk/core/module.h>
#include <dk/design/glyph.h>
#include <dk/platform/host.h>
#include <dk/platform/input_event.h>
#include <dk/platform/ui.h>

static dk_ui *ui;
static dk_ui_view *full, *overlay;
static int32_t r_row1 = 1, r_row2 = 1;
static uint32_t enc_n, enc_control, enc_coarse, last_key, last_flags, key_events;
static uint32_t enc_flags;
static uint32_t key_log[8]; /* the last 8 key events: (control << 8) | flags, newest last */
static int32_t enc_delta;
static volatile int32_t selected_track = -2;
static uint32_t draws_full, draws_overlay, closed_full, closed_overlay, done_n, key_n;
static char done_text[16];
static volatile uint32_t close_overlay;

/* The view's own glyph: a 9 x 9 box outline (one frame); bit 31 of a column is its top row. The canvas `glyph` call draws it. */
static const uint32_t box_frames[9] = {0xff800000u, 0x80800000u, 0x80800000u,
                                       0x80800000u, 0x80800000u, 0x80800000u,
                                       0x80800000u, 0x80800000u, 0xff800000u};
static const dk_glyph box = {
    .w = 9, .h = 9, .kind = DK_GLYPH_KIND_STATIC, .frame_count = 1, .frames = box_frames};

static void draw_full(void *arg, const dk_canvas *c)
{
    (void)arg;
    draws_full++;
    c->frame_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 1);
    c->text(c, 4, 4, "UI VIEW");
    c->glyph(c, &box, 0, 100, 4);
}

static void draw_overlay(void *arg, const dk_canvas *c)
{
    (void)arg;
    draws_overlay++;
    c->fill_rect(c, 30, 20, 97, 43, 0);
    c->frame_rect(c, 30, 20, 97, 43, 1);
    c->text(c, 36, 28, "OVERLAY");
}

static void text_done(void *arg, const char *text)
{
    (void)arg;
    done_n++;
    uint32_t i = 0;
    while (text[i] && i < sizeof done_text - 1) {
        done_text[i] = text[i];
        i++;
    }
    while (i < sizeof done_text)
        done_text[i++] = 0;
}

static const dk_ui_text_input_desc input = {
    .title = "NAME", .initial = "AB", .max_len = 8, .done = text_done, .arg = 0};

static int32_t key_full(dk_key key, uint32_t down)
{
    if (!down)
        return 1;
    if (key == DK_KEY_LEFT)
        return 1;
    /* key_n counts the presses the view used (YES, NO); other keys pass on and are seen only in last_key */
    if (key == DK_KEY_YES) {
        key_n++;
        (void)dk_ui_text_input(ui, &input);
        return 1;
    }
    if (key == DK_KEY_NO) {
        key_n++;
        dk_ui_view_close(full);
        return 1;
    }
    return 0;
}

/* The one input callback of the view: keys (press and release) and encoder turns, recorded for the report. */
static int32_t input_full(void *arg, const dk_input_event *e)
{
    (void)arg;
    if (e->kind == DK_INPUT_ENCODER) {
        enc_control = e->control;
        enc_delta = e->delta;
        enc_coarse = e->coarse;
        enc_flags = e->flags;
        enc_n++;
        return 1;
    }
    last_key = e->control;
    last_flags = e->flags;
    for (uint32_t i = 0; i + 1 < 8; i++)
        key_log[i] = key_log[i + 1];
    key_log[7] = (e->control << 8) | e->flags;
    key_events++;
    return key_full((dk_key)e->control, e->flags & DK_INPUT_FLAG_DOWN);
}

static void closed_full_fn(void *arg)
{
    (void)arg;
    full = 0;
    closed_full++;
}

static void closed_overlay_fn(void *arg)
{
    (void)arg;
    overlay = 0;
    closed_overlay++;
}

static const dk_ui_view_desc full_desc = {.size = sizeof(dk_ui_view_desc),
                                          .id = "full",
                                          .draw = draw_full,
                                          .input = input_full,
                                          .closed = closed_full_fn};
static const dk_ui_view_desc overlay_desc = {.size = sizeof(dk_ui_view_desc),
                                             .id = "overlay",
                                             .flags = DK_UI_VIEW_OVERLAY,
                                             .draw = draw_overlay,
                                             .closed = closed_overlay_fn};

/* PROBE, lane led-probe only (view LED claim): the NO chord and the entry that claims an LED. The kind 0x7f entry is no chord: `control` is `can`,
   `group` the firmware LED id, `set` the value byte. */
static dk_chord probe_chords[2];
static uint32_t probe_on = 1, probe_can = 1, probe_fault;

static int32_t led_can(void)
{
    if (probe_fault)
        __builtin_trap();
    return (int32_t)probe_can;
}

static void claim(dk_ui_view *v)
{
    if (v)
        (void)dk_ui_view_set_chords(v, probe_chords, probe_on ? 2 : 0, 0);
}

static void open_full(void *arg)
{
    (void)arg;
    full = dk_ui_view_open(ui, &full_desc);
    claim(full);
}

static void open_overlay(void *arg)
{
    (void)arg;
    if (!overlay)
        overlay = dk_ui_view_open(ui, &overlay_desc);
    claim(overlay);
}

static int32_t command(uint32_t cmd, uint32_t seq, const void *request, uint32_t len, void *reply)
{
    uint8_t *out = reply;
    (void)seq;
    if (cmd != 0x0f)
        return -50;
    if (len == 1 && ((const uint8_t *)request)[0] == 1) {
        close_overlay = 1;
        return 0;
    }
    if (len >= 1) {
        const uint8_t *b = request;
        if (len == 3 && b[0] == 2) { /* PROBE: LED id and value */
            probe_chords[1].group = b[1];
            probe_chords[1].set = b[2];
        } else if (len == 2 && b[0] == 3) /* PROBE: the answer of `can` */
            probe_can = b[1];
        else if (len == 1 && b[0] == 4) /* PROBE: `can` faults from now on */
            probe_fault = 1;
        else if (len == 2 && b[0] == 5) { /* PROBE: the next open declares the entry or not */
            probe_on = b[1];
            claim(full);
            claim(overlay);
        } else
            return -50;
        return 0;
    }
    dk_bytes_put32(out + 0, (uint32_t)r_row1);
    dk_bytes_put32(out + 4, (uint32_t)r_row2);
    dk_bytes_put32(out + 8, full != 0);
    dk_bytes_put32(out + 12, overlay != 0);
    dk_bytes_put32(out + 16, draws_full);
    dk_bytes_put32(out + 20, draws_overlay);
    dk_bytes_put32(out + 24, closed_full);
    dk_bytes_put32(out + 28, closed_overlay);
    dk_bytes_put32(out + 32, done_n);
    dk_bytes_put32(out + 36, key_n);
    dk_bytes_put32(out + 56, enc_n);
    dk_bytes_put32(out + 60, enc_control);
    dk_bytes_put32(out + 64, (uint32_t)enc_delta);
    dk_bytes_put32(out + 68, enc_coarse);
    dk_bytes_put32(out + 72, last_key);
    dk_bytes_put32(out + 76, last_flags);
    dk_bytes_put32(out + 80, key_events);
    dk_bytes_put32(out + 84, (uint32_t)selected_track);
    for (uint32_t i = 0; i < sizeof done_text; i++)
        out[40 + i] = (uint8_t)done_text[i];
    for (uint32_t i = 0; i < 8; i++)
        dk_bytes_put32(out + 88 + 4 * i, key_log[i]);
    dk_bytes_put32(out + 120, enc_flags);
    return 124;
}

static int32_t init(dk_module_ctx *ctx)
{
    int32_t r = dk_ui_open(ctx, &ui);
    if (r != DK_OK)
        return r;
    probe_chords[0] = (dk_chord){.kind = DK_INPUT_KEY, .control = DK_KEY_NO, .clear = 0};
    probe_chords[1] =
        (dk_chord){.kind = 0x7f, .control = (dk_key)(uintptr_t)led_can, .group = 14, .set = 0x71};
    r_row1 = dk_ui_settings_row(ui, "VIEW DEMO", open_full, 0);
    r_row2 = dk_ui_settings_row(ui, "OVERLAY DEMO", open_overlay, 0);
    dk_host_register(0x0f, 1, command);
    return DK_OK;
}

static void tick(dk_module_ctx *ctx)
{
    (void)ctx;
    selected_track =
        dk_selected_track(); /* an import of context ui: the UI pass is where it may be called */
    if (close_overlay) {
        close_overlay = 0;
        dk_ui_view_close(overlay);
    }
}

const dk_module_def dk_module = {.init = init, .tick = tick};
