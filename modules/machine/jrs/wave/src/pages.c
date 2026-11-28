/* The two canvas pages of WAVE. Page 1 is the stock SRC page with the module's glyphs over it; page 2 shows the frames the two readers
   play and their mix, with the table tools' values on A, G and H. UI task only. */
#include "wave.h"
#include "table_view.h"
#include "wave_job.h"

/* The label boxes of F and G on page 1 (canvas pixels): the label row under the knobs. */
#define WARP_X0 24
#define WARP_X1 48
#define DET_X0 52
#define DET_X1 74
#define LABEL_Y0 45
#define LABEL_Y1 52

const char *const wave_mode_name[WT_CONV_MODES] = {"FRMS", "PTCH", "SPEC"};
wave_tools wave_tool = {0, WT_CONV_FRAMES, 2};

void wave_tools_load(void)
{
    uint8_t v[4];
    if (!wave.settings ||
        dk_settings_get(wave.settings, "tools", v, sizeof v) != (int32_t)sizeof v || v[0] != 1)
        return;
    wave_tool.seed = (uint16_t)(((unsigned)v[1] << 8 | v[2]) % (WAVE_SEED_MAX + 1u));
    wave_tool.mode = (uint8_t)((v[3] >> 4) % WT_CONV_MODES);
    wave_tool.frames = v[3] & 3u;
}

void wave_tools_turn(unsigned control, int32_t delta)
{
    int32_t v;
    uint8_t out[4];
    if (control == 0) {
        v = (int32_t)wave_tool.seed + delta;
        wave_tool.seed =
            (uint16_t)(v<0 ? 0 : v>(int32_t) WAVE_SEED_MAX ? (int32_t)WAVE_SEED_MAX : v);
    } else if (control == 1) {
        v = (int32_t)wave_tool.mode + delta;
        wave_tool.mode = (uint8_t)(v < 0 ? 0 : v >= WT_CONV_MODES ? WT_CONV_MODES - 1 : v);
    } else {
        v = (int32_t)wave_tool.frames + delta;
        wave_tool.frames = (uint8_t)(v < 0 ? 0 : v > 3 ? 3 : v);
    }
    out[0] = 1;
    out[1] = (uint8_t)(wave_tool.seed >> 8);
    out[2] = (uint8_t)wave_tool.seed;
    out[3] = (uint8_t)(wave_tool.mode << 4 | wave_tool.frames);
    if (wave.settings)
        (void)dk_settings_put(wave.settings, "tools", out, sizeof out);
}

/* Pixel width of a string in the firmware's proportional font (1 px between glyphs), as XFADE and SHOT measure it. Replace it with a
   firmware-centred text call on the canvas (planned SDK change). */
static int text_width(const char *s)
{
    int width = 0, n = 0;
    for (; *s; s++, n++)
        width += *s == 'T' || *s == 'x' || *s == '1' || *s == 'I' ? 3
                 : *s == 'M'                                      ? 5
                 : *s == '.'                                      ? 1
                                                                  : 4;
    return n ? width + n - 1 : 0;
}

/* Draws s centred on centre2 / 2 (doubled coordinate, so half pixels work), rounding down. */
static void text_centered(const dk_page_canvas_v1 *canvas, int centre2, int y, const char *s)
{
    int w = text_width(s);
    canvas->text((centre2 - (w ? w - 1 : 0)) / 2, y, s);
}

static unsigned unit(int32_t raw)
{
    unsigned value = raw <= 0 ? 0 : (unsigned)raw >> 8;
    return value > 127 ? 127 : value;
}

/* The stock SAMP box of the SRC page, 21 x 15, with a plain inverted block where stock has the bank letter; the pair number is text. */
static const uint32_t tbl_box[15] = {0x0ffffe, 0x1fc001, 0x1fc001, 0x1fc001, 0x1fc001,
                                     0x1fc001, 0x1fc001, 0x1fc001, 0x1fc001, 0x1fc001,
                                     0x1fc001, 0x1fc001, 0x1fc001, 0x1fc001, 0x0ffffe};
static const uint32_t mini_tbl[9] = {0x0ffffe, 0x1fc001, 0x1fc001, 0x1fc001, 0x1fc001,
                                     0x1fc001, 0x1fc001, 0x1fc001, 0x0ffffe};

/* Draws `n` bitmap rows at (x, y): bit (top - i) of a row is pixel x + i; set runs become rectangles. */
static void draw_rows(const dk_page_canvas_v1 *c, int x, int y, const uint32_t *rows, int n,
                      int top)
{
    for (int r = 0; r < n; r++)
        for (int i = 0; i <= top; i++) {
            if (!((rows[r] >> (top - i)) & 1u))
                continue;
            int j = i;
            while (j < top && ((rows[r] >> (top - j - 1)) & 1u))
                j++;
            c->fill_rect(x + i, y + r, x + j, y + r, 1);
            i = j;
        }
}

/* The stock LEV fader of knob H, drawn at canvas (82, 29): a 9 x 17 rounded frame, filled from the bottom by `level` (0 .. 127) over
   its 13 inner rows, the empty rows above dotted at the inner edges every second row; the label LEV under it. */
static void draw_lev(const dk_page_canvas_v1 *c, unsigned level)
{
    c->fill_rect(76, 27, 98, 52, 0);
    c->fill_rect(83, 29, 89, 29, 1);
    c->fill_rect(83, 45, 89, 45, 1);
    c->fill_rect(82, 30, 82, 44, 1);
    c->fill_rect(90, 30, 90, 44, 1);
    unsigned rows = (level > 127 ? 127 : level) * 13 / 127;
    if (rows)
        c->fill_rect(84, 44 - (int)rows, 88, 43, 1);
    for (int y = 31; y < 44 - (int)rows; y += 2) {
        c->fill_rect(84, y, 84, y, 1);
        c->fill_rect(88, y, 88, y, 1);
    }
    c->text(80, 52, "LEV");
}

/* A number as text; `digits` 4 pads it with zeros to four digits (the seed), 0 writes it as it is. */
static void number_text(char *out, unsigned value, unsigned digits)
{
    unsigned n = 0;
    for (unsigned d = 1000; d; d /= 10)
        if (value >= d || d == 1 || digits == 4)
            out[n++] = (char)('0' + value / d % 10);
    out[n] = 0;
}

/* Signed text: "0", "+12", "-5". */
static void signed_text(char *out, int value)
{
    unsigned n = 0;
    if (value)
        out[n++] = value < 0 ? '-' : '+';
    number_text(out + n, (unsigned)(value < 0 ? -value : value), 0);
}

/* A bipolar knob's label away from 0: the signed value -64 .. +63 over the stock label (at 0 the stock label stays). */
static void bipolar_label(const dk_page_canvas_v1 *c, int x0, int x1, int v)
{
    char text[5];
    if (!v)
        return;
    signed_text(text, v);
    c->fill_rect(x0, LABEL_Y0, x1, LABEL_Y1, 0);
    text_centered(c, x0 + x1, LABEL_Y1, text);
}

static unsigned sample_visual(int status)
{
    return status == DK_SAMPLE_UNUSED ? DK_WIDGET_SAMPLE_EMPTY
           : status < 0               ? DK_WIDGET_SAMPLE_MISSING
                                      : DK_WIDGET_SAMPLE_LOADING;
}

void wave_controls_draw(void *arg, const dk_page_frame *f)
{
    (void)arg;
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count < WAVE_P_COUNT)
        return;
    const dk_page_canvas_v1 *c = &f->canvas;
    unsigned pair = unit(f->word_values[WAVE_P_TBL]) % WAVE_PAIRS;
    uint32_t token;
    /* A gets the TUNE glyph at its rest value (README.md "TUNE"), D the table box, F and G their signed values, H the stock-looking
       LEV. The native labels and the B, C, E, F, G encoders stay stock. */
    c->fill_rect(0, 0, 23, 19, 0);
    dk_page_tune(c, 1, 2, 0);
    bipolar_label(c, WARP_X0, WARP_X1, (int)unit(f->word_values[WAVE_P_WARP]) - WAVE_BIPOLAR_ZERO);
    bipolar_label(c, DET_X0, DET_X1, (int)unit(f->word_values[WAVE_P_DET]) - WAVE_BIPOLAR_ZERO);
    draw_lev(c, unit(f->level));
    c->fill_rect(76, 0, 98, 19, 0);
    if (!table_view_frames(wave_slot(pair, 0), &token)) {
        dk_page_sample(c, 76, 0, pair,
                       sample_visual(dk_sample_pool_status(wave.pool, wave_slot(pair, 0))));
        return;
    }
    draw_rows(c, 76, 3, tbl_box, 15, 20);
    char text[2] = {(char)('1' + pair), 0};
    text_centered(c, 179, 12, text);
}

/* ---- page 2 (wide canvas, 107 x 53), in the layout of the stock SRC page 2: mini glyphs over A .. D, the plot, labels over E .. H ---- */

/* A dotted mini box, rows 2 .. 10, between x0 and x1: the stock empty knob of the top row. */
static void dotted_box(const dk_page_canvas_v1 *c, int x0, int x1)
{
    for (int x = x0 + 1; x < x1; x += 2) {
        c->fill_rect(x, 2, x, 2, 1);
        c->fill_rect(x, 10, x, 10, 1);
    }
    for (int y = 3; y <= 9; y += 2) {
        c->fill_rect(x0, y, x0, y, 1);
        c->fill_rect(x1, y, x1, y, 1);
    }
}

#define PLOT_W ((int)TABLE_VIEW_COLUMNS)
#define PLOT_TOP 14
#define PLOT_MID 28
#define PLOT_HALF 13

/* One plot at x: the zero line dotted, then the columns (min .. max of the frame), `peak` over PLOT_HALF rows. */
static void plot(const dk_page_canvas_v1 *c, int x, const dk_sample_peak *col, int32_t peak)
{
    for (int i = 0; i < PLOT_W; i += 2)
        c->fill_rect(x + i, PLOT_MID, x + i, PLOT_MID, 1);
    for (int i = 0; col && i < PLOT_W; i++)
        c->fill_rect(x + i, PLOT_MID - col[i].max * PLOT_HALF / peak, x + i,
                     PLOT_MID - col[i].min * PLOT_HALF / peak, 1);
}

/* The largest sample of a frame's columns, at least `floor`. */
static int32_t peak_of(const dk_sample_peak *col, int32_t floor)
{
    for (int i = 0; col && i < PLOT_W; i++) {
        if (col[i].max > floor)
            floor = col[i].max;
        if (-col[i].min > floor)
            floor = -col[i].min;
    }
    return floor;
}

/* The mix the DSP plays, drawn from the two frames: column x reads both at the phase WARP bends it to (src/dsp/wave.s: g = q (c1 + c3
   q^2), q = -1/2 .. 1/2) and BLND mixes them. `warp` and `blend` are knob units. */
static void mix_columns(dk_sample_peak *out, const dk_sample_peak *a, const dk_sample_peak *b,
                        unsigned warp, unsigned blend)
{
    int32_t w = (int32_t)warp - WAVE_BIPOLAR_ZERO;
    int32_t bend =
        w >= 0 ? w * 8192 / 63 : w * 4096 / 64; /* a, Q12: 0 .. 2 above the centre, -1 .. 0 below */
    for (int x = 0; x < PLOT_W; x++) {
        int32_t q = (x * 2 + 1) * 4096 / (PLOT_W * 2) - 2048; /* Q12 */
        int32_t t = 4096 - bend / 2 + ((2 * bend * ((q * q) >> 12)) >> 12);
        int32_t at = (((q * t) >> 12) + 2048) * PLOT_W / 4096;
        at = at < 0 ? 0 : at >= PLOT_W ? PLOT_W - 1 : at;
        out[x].min =
            (int16_t)((a[at].min * (int32_t)(127 - blend) + b[at].min * (int32_t)blend) / 127);
        out[x].max =
            (int16_t)((a[at].max * (int32_t)(127 - blend) + b[at].max * (int32_t)blend) / 127);
    }
}

/* The frame of a reader at POS `pos` (knob units) in a table of n frames: the nearest one. */
static unsigned frame_at(unsigned pos, unsigned n)
{
    return n > 1 ? (pos * (n - 1) + 63) / 127 : 0;
}

void wave_table_draw(void *arg, const dk_page_frame *f)
{
    (void)arg;
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count < WAVE_P_COUNT)
        return;
    const dk_page_canvas_v1 *c = &f->canvas;
    static const dk_sample_peak flat[TABLE_VIEW_COLUMNS];
    dk_sample_peak mixed[TABLE_VIEW_COLUMNS];
    char text[8];
    unsigned pair = unit(f->word_values[WAVE_P_TBL]) % WAVE_PAIRS;
    unsigned pos_a = unit(f->word_values[WAVE_P_POSA]), pos_b = unit(f->word_values[WAVE_P_POSB]);
    unsigned slot_a = wave_slot(pair, 0), slot_b = wave_slot(pair, 1);
    uint32_t token_a = 0, token_b = 0;
    unsigned n_a = table_view_frames(slot_a, &token_a), n_b = table_view_frames(slot_b, &token_b);
    if (!n_b) { /* no table B: reader B plays table A */
        slot_b = slot_a;
        token_b = token_a;
        n_b = n_a;
    }
    /* The top row: the seed over A, POS A and POS B in the dotted boxes of B and C, the pair over D. */
    dotted_box(c, 4, 28);
    number_text(text, wave_tool.seed, 4);
    text_centered(c, 32, 8, text);
    dotted_box(c, 34, 50);
    number_text(text, pos_a, 0);
    text_centered(c, 84, 8, text);
    dotted_box(c, 60, 76);
    number_text(text, pos_b, 0);
    text_centered(c, 136, 8, text);
    if (n_a) {
        draw_rows(c, 84, 2, mini_tbl, 9, 20);
        text[0] = (char)('1' + pair);
        text[1] = 0;
        text_centered(c, 194, 8, text);
    } else
        dotted_box(c, 84, 104);
    /* The plots: table A's frame, table B's frame, the mix. A running job shows its progress instead. */
    int progress = wave_job_progress();
    if (progress >= 0) {
        c->fill_rect(3, PLOT_MID - 3, 104, PLOT_MID - 3, 1);
        c->fill_rect(3, PLOT_MID + 3, 104, PLOT_MID + 3, 1);
        c->fill_rect(3, PLOT_MID - 3, 3, PLOT_MID + 3, 1);
        c->fill_rect(104, PLOT_MID - 3, 104, PLOT_MID + 3, 1);
        if (progress)
            c->fill_rect(5, PLOT_MID - 1, 5 + progress * 97 / 100, PLOT_MID + 1, 1);
        text_centered(c, 107, PLOT_MID - 6, "BUILDING TABLE");
    } else {
        const dk_sample_peak *a =
            n_a ? table_view_frame(0, slot_a, token_a, frame_at(pos_a, n_a)) : 0;
        const dk_sample_peak *b =
            n_b ? table_view_frame(1, slot_b, token_b, frame_at(pos_b, n_b)) : 0;
        /* one scale for the three plots: the louder frame fills the height (a table quieter than 1 / 16 of full scale stays small) */
        int32_t peak = peak_of(b, peak_of(a, 2048));
        plot(c, 3, a, peak);
        plot(c, 38, b, peak);
        mix_columns(mixed, a ? a : flat, b ? b : flat, unit(f->word_values[WAVE_P_WARP]),
                    unit(f->word_values[WAVE_P_BLND]));
        plot(c, 73, a || b ? mixed : 0, peak);
        c->fill_rect(3, PLOT_TOP - 1, 8, PLOT_TOP + 6, 0);
        c->text(3, PLOT_TOP + 5, "A");
        c->fill_rect(38, PLOT_TOP - 1, 43, PLOT_TOP + 6, 0);
        c->text(38, PLOT_TOP + 5, "B");
        for (int y = PLOT_TOP; y <= PLOT_MID + PLOT_HALF + 1;
             y += 2) /* the mix is set apart by a dotted rule */
            c->fill_rect(71, y, 71, y, 1);
    }
    /* The bottom row: F the conversion mode, G the frame count, H the way to the envelope. */
    text_centered(c, 84, 52, wave_mode_name[wave_tool.mode % WT_CONV_MODES]);
    number_text(text, wave_tools_frames(), 0);
    text_centered(c, 132, 52, text);
    c->text(88, 52, "ENV");
}

void wave_table_event(void *arg, const dk_page_event *event)
{
    (void)arg;
    if (event->version != 1 || event->size < sizeof(*event) || event->control > 2)
        return;
    int32_t delta = event->delta;
    /* the seed runs with the knob, by hundreds with FUNC; mode and frame count step once an event */
    if (event->control != 0)
        delta = delta < 0 ? -1 : delta > 0 ? 1 : 0;
    else if (event->coarse)
        delta *= 100;
    wave_tools_turn(event->control, delta);
}
