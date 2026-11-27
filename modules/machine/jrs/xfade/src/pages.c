#include "xfade.h"

/* UI-only state. The STRT/LEN words continue through native editing;
   zoom consumes its own turn and never writes a parameter or sample epoch. */
#define PLOT_WIDTH 95u
/* G's label box on page 1 (canvas pixels): the label row under the G knob. */
#define SPEED_X0 52
#define SPEED_X1 74
#define SPEED_Y0 45
#define SPEED_Y1 52
#define ZOOM_STEPS_MAX 128    /* 16 doublings */
static int32_t page_zoom[16]; /* per track step index z: ratio 2^(z/8), one detent = one step */
static uint32_t last_start[16], last_end[16]; /* words seen at the last draw */
static uint8_t focus_end[16]; /* the active marker is the end (LEN was turned; else STRT) */
static uint8_t left_range
    [16]; /* page 1 was drawn since the last page-2 draw: the next page-2 draw is an entry */
static uint32_t view_first[16], view_span[16],
    view_frames[16]; /* viewport kept per track, and the span/frames it was computed for */

/* Pixel width of a string in the firmware's proportional font. Measured from the DN2 1.12
   framebuffer: 1 px between glyphs. Replace it with a firmware-centred text call on the
   canvas (planned SDK change). */
static int text_width(const char *s)
{
    int width = 0, n = 0;
    for (; *s; s++, n++)
        width += *s == 'T' || *s == 'x' || *s == '1' ? 3 : *s == 'M' ? 5 : *s == '.' ? 1 : 4;
    return n ? width + n - 1 : 0;
}

/* Draws s centred on centre2 / 2 (doubled coordinate, so half pixels work), rounding down. */
static void text_centered(const dk_page_canvas_v1 *canvas, int centre2, int y, const char *s)
{
    int w = text_width(s);
    int left = (centre2 - (w ? w - 1 : 0)) / 2;
    canvas->text(left, y, s);
}

static unsigned unit(int32_t raw)
{
    unsigned value = raw <= 0 ? 0 : (unsigned)raw >> 8;
    return value > 127 ? 127 : value;
}

static unsigned sample_visual(int ready, int status)
{
    return ready == 0                   ? DK_WIDGET_SAMPLE_READY
           : status == DK_SAMPLE_UNUSED ? DK_WIDGET_SAMPLE_EMPTY
           : status < 0                 ? DK_WIDGET_SAMPLE_MISSING
                                        : DK_WIDGET_SAMPLE_LOADING;
}

/* The stock DT2 1.17 PLAY icons (REV, REV.L, FWD.L, FWD), 17 x 15, read pixel by pixel from the stock SRC page: bit (16 - x) of row y. */
static const uint32_t play_icons[4][15] = {
    {0x00000, 0x10001, 0x10001, 0x10001, 0x10001, 0x11001, 0x13001, 0x17fff, 0x13001, 0x11001,
     0x10001, 0x10001, 0x10001, 0x10001, 0x00000},
    {0x00200, 0x00600, 0x0efc0, 0x10620, 0x10220, 0x10027, 0x10025, 0x10026, 0x10025, 0x10025,
     0x11020, 0x11820, 0x0fdc0, 0x01800, 0x01000},
    {0x01000, 0x01800, 0x0fdc0, 0x11820, 0x11020, 0x10027, 0x10024, 0x10027, 0x10024, 0x10024,
     0x10220, 0x10620, 0x0efc0, 0x00600, 0x00200},
    {0x00000, 0x10001, 0x10001, 0x10001, 0x10001, 0x10011, 0x10019, 0x1fffd, 0x10019, 0x10011,
     0x10001, 0x10001, 0x10001, 0x10001, 0x00000},
};
/* The stock SAMP box, 21 x 15: the inverted bank block with its A, the frame; the slot number is drawn as text. */
static const uint32_t samp_box[15] = {0x0ffffe, 0x1fc001, 0x1fc001, 0x1fc001, 0x1fc001,
                                      0x18c001, 0x1ac001, 0x18c001, 0x1ac001, 0x1ac001,
                                      0x1fc001, 0x1fc001, 0x1fc001, 0x1fc001, 0x0ffffe};

/* The stock LEV fader of knob H, drawn at canvas (82, 29): a 9 x 17 rounded frame, filled from the bottom by `level` (0 .. 127) over its
   13 inner rows, the empty rows above dotted at the inner edges every second row; the label LEV under it. */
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

/* Signed text: "0", "+12", "-5". */
static void signed_text(char *out, int value)
{
    unsigned m = (unsigned)(value < 0 ? -value : value), n = 0;
    if (value)
        out[n++] = value < 0 ? '-' : '+';
    if (m >= 10)
        out[n++] = (char)('0' + m / 10);
    out[n++] = (char)('0' + m % 10);
    out[n] = 0;
}

/* G's label as SPEED shows it: "SPEED" at 0, else the signed value -64 .. +63, in the stock label row under the knob. */
static void speed_label(const dk_page_canvas_v1 *c, int v)
{
    char text[5];
    const char *shown = "SPEED";
    if (v) {
        signed_text(text, v);
        shown = text;
    }
    c->fill_rect(SPEED_X0, SPEED_Y0, SPEED_X1, SPEED_Y1, 0);
    text_centered(c, SPEED_X0 + SPEED_X1, SPEED_Y1, shown);
}

void xfade_controls_draw(const dk_page_frame *f)
{
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count < XFADE_P_COUNT)
        return;
    const dk_page_canvas_v1 *c = &f->canvas;
    left_range[f->track] = 1;
    unsigned slot = unit(f->word_values[XFADE_P_SAMP]);
    dk_sample_info info;
    int ready = sample_view_update(&xfade_samples, slot, &info, 0);
    /* B and D get the stock PLAY icon and SAMP box, G SPEED's signed value, H the stock-looking LEV. The native labels and the A (the
       stock TUNE), C, E, F, G encoders stay stock; without the stock binding A gets the TUNE glyph at its rest value. */
    if (!XFADE_STOCK_TUNE) {
        c->fill_rect(0, 0, 23, 19, 0);
        dk_page_tune(c, 1, 2, 0);
    }
    unsigned play = unit(f->word_values[XFADE_P_PLAY]);
    c->fill_rect(24, 0, 47, 19, 0);
    draw_rows(c, 26, 3, play_icons[play & 3u], 15, 16);
    speed_label(c, (int)unit(f->word_values[XFADE_P_SPEED]) - XFADE_SPEED_ZERO);
    draw_lev(c, unit(f->level));
    c->fill_rect(76, 0, 98, 19, 0);
    int status = ready == 0 ? DK_SAMPLE_READY : sample_view_status(&xfade_samples, slot);
    if (ready != 0) {
        dk_page_sample(c, 76, 0, slot, sample_visual(ready, status));
        return;
    }
    draw_rows(c, 76, 3, samp_box, 15, 20);
    char text[3] = {0};
    unsigned shown = slot + 1;
    text[0] = (char)(shown < 10 ? '0' + shown : '1');
    text[1] = (char)(shown < 10 ? 0 : '0' + shown % 10);
    text_centered(c, 179, 12, text);
}

/* "x" + ratio: one decimal below 10 (x1.4), none from 10 (x512), xMAX above 9999. 5 characters at most. */
static void zoom_number(const dk_page_canvas_v1 *c, int centre2, int y, unsigned ratio)
{
    char text[6];
    unsigned tenths = (ratio * 10u + 128u) / 256u;
    text[0] = 'x';
    if (tenths < 100) {
        text[1] = (char)('0' + tenths / 10);
        text[2] = '.';
        text[3] = (char)('0' + tenths % 10);
        text[4] = 0;
    } else {
        unsigned value = (ratio + 128u) / 256u;
        if (value > 9999) {
            text[1] = 'M';
            text[2] = 'A';
            text[3] = 'X';
            text[4] = 0;
        } else {
            char *at = text + sizeof(text) - 1;
            *at = 0;
            do {
                *--at = (char)('0' + value % 10);
                value /= 10;
            } while (value);
            char *out = text + 1;
            while (*at)
                *out++ = *at++;
            *out = 0;
        }
    }
    text_centered(c, centre2, y, text);
}

/* Q8 ratio of zoom step z: 2^(z/8). */
static unsigned zoom_ratio(unsigned z)
{
    static const uint16_t eighth[8] = {256, 279, 304, 332, 362, 395, 431, 470};
    return (unsigned)eighth[z % 8] << (z / 8);
}

/* The DSP maps a STRT or end (STRT + LEN) word to a frame: frames * word / 32512, word = unit << 8. */
static uint32_t word_frame(uint32_t frames, unsigned unit_value)
{
    uint32_t frame = dk_sample_view_fraction(frames, unit_value << 8, 32512);
    return frame > frames ? frames : frame;
}

/* ---- page 2, drawn like the stock SRC page 2 (read pixel by pixel from the 1.17 emulator, wide canvas at global x17, y11) ---- */

/* The top row's mini glyphs, 9 rows: TUNE and SAMP frames (21 wide, bit 20 - x), the PLAY icons (17 wide, bit 16 - x; the loop icons are
   drawn in the stock style: the stock mini loop icons were not captured). */
static const uint32_t mini_tune[9] = {0xffbfe,  0x100001, 0x100001, 0x100001, 0x100001,
                                      0x100001, 0x192093, 0x100001, 0xffbfe};
static const uint32_t mini_samp[9] = {0x0ffffe, 0x1fc001, 0x18c001, 0x1ac001, 0x18c001,
                                      0x1ac001, 0x1ac001, 0x1fc001, 0x0ffffe};
static const uint32_t mini_play[4][7] = {
    {0x10001, 0x11001, 0x13001, 0x17fff, 0x13001, 0x11001, 0x10001},
    {0x03fe0, 0x04017, 0x0e015, 0x1f016, 0x04015, 0x04015, 0x03fe0},
    {0x0ff80, 0x10047, 0x101f4, 0x100e7, 0x10044, 0x10044, 0x0ff80},
    {0x10001, 0x10011, 0x10019, 0x1fffd, 0x10019, 0x10011, 0x10001},
};

static void number_text(char *out, unsigned value)
{
    unsigned n = 0;
    if (value >= 100)
        out[n++] = (char)('0' + value / 100);
    if (value >= 10)
        out[n++] = (char)('0' + value / 10 % 10);
    out[n++] = (char)('0' + value % 10);
    out[n] = 0;
}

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

/* The top row: mini TUNE with the stock tune's value in semitones (0 without the stock binding), mini PLAY, the dotted C box with XFD's
   value, mini SAMP. */
static void page2_top(const dk_page_frame *f, unsigned slot, int ready)
{
    const dk_page_canvas_v1 *c = &f->canvas;
    char text[6];
    draw_rows(c, 6, 2, mini_tune, 9, 20);
    int tune = xfade_stock_tune_semitones(f);
    signed_text(text, tune);
    /* the box holds two characters: +12 is shown as 12 (shortcut: -10 .. -60 still overlap the frame; a 3x5 font if it matters) */
    text_centered(c, 34, 8, tune >= 10 ? text + 1 : text);
    unsigned play = unit(f->word_values[XFADE_P_PLAY]);
    draw_rows(c, 34, 3, mini_play[play & 3u], 7, 16);
    dotted_box(c, 60, 76);
    unsigned xfd = unit(f->word_values[XFADE_P_XFD]);
    if (xfd) {
        number_text(text, xfd);
        text_centered(c, 136, 8, text);
    }
    if (ready != 0) {
        dotted_box(c, 84, 104); /* no sample in the slot (empty, loading or missing) */
        return;
    }
    draw_rows(c, 84, 2, mini_samp, 9, 20);
    number_text(text, slot + 1);
    text_centered(c, 194, 8, text);
}

/* The bottom row under E F G H: STRT, LEN, SPEED ("SPD", or its signed value away from 0), ZOOM (or the zoom ratio when zoomed in), and the
   mini LEV of the track level at the right edge. */
static void page2_bottom(const dk_page_frame *f, unsigned ratio)
{
    const dk_page_canvas_v1 *c = &f->canvas;
    char text[5];
    c->text(8, 52, "STRT");
    c->text(36, 52, "LEN");
    int speed = (int)unit(f->word_values[XFADE_P_SPEED]) - XFADE_SPEED_ZERO;
    if (speed) {
        signed_text(text, speed);
        text_centered(c, 132, 52, text);
    } else
        text_centered(c, 132, 52, "SPD");
    if (ratio > DK_SAMPLE_ZOOM_ONE)
        zoom_number(c, 176, 52, ratio);
    else
        text_centered(c, 176, 52, "ZOOM");
    unsigned level = unit(f->level), n = level * 4u / 127u;
    c->fill_rect(101, 47, 105, 47, 1);
    c->fill_rect(101, 52, 105, 52, 1);
    c->fill_rect(101, 48, 101, 51, 1);
    c->fill_rect(105, 48, 105, 51, 1);
    if (n)
        c->fill_rect(102, 52 - (int)n, 104, 51, 1);
}

/* Plot geometry: waveform columns at x 9 .. 103 (PLOT_WIDTH), rows 14 .. 43, the centre line on row 28; markers between x 8 and 104. */
#define PLOT_LEFT 9
#define PLOT_TOP 14
#define PLOT_BOTTOM 43
#define PLOT_MID 28

/* The x of frame `frame` in the viewport [first, first + span]: 8 .. 104, or -1 outside it. */
static int plot_x(uint32_t frame, uint32_t first, uint32_t span)
{
    if (frame < first || frame - first > span)
        return -1;
    return 8 + (int)dk_sample_view_fraction(frame - first, PLOT_WIDTH + 1, span);
}

/* The waveform (peak columns, auto-scaled up to 8x), the centre line, and the stock dotted START and END markers. */
static void page2_plot(const dk_page_canvas_v1 *c, uint32_t frames, uint32_t first, uint32_t span,
                       const dk_sample_peak *peaks, unsigned bins, const dk_sample_peak *window,
                       unsigned count, const dk_sample_peak *prev, uint32_t pfirst, uint32_t pspan,
                       unsigned pcols, uint32_t start_frame, uint32_t end_frame, int32_t play_frame)
{
    int use_columns = window && count == PLOT_WIDTH, have_prev = prev && pcols && pspan;
    uint32_t bin_width = (frames + DK_SAMPLE_PEAK_BINS - 1) / DK_SAMPLE_PEAK_BINS, amp = 0;
    int any = use_columns || have_prev || (peaks && bins);
    c->fill_rect(PLOT_LEFT, PLOT_MID, PLOT_LEFT + PLOT_WIDTH - 1, PLOT_MID, 1);
    for (uint32_t x = 0; any && x < PLOT_WIDTH; x++) {
        int32_t min, max;
        if (dk_sample_view_column(use_columns, window, peaks, bins, bin_width, have_prev, prev,
                                  pfirst, pspan, pcols, first, span, PLOT_WIDTH, x, &min, &max)) {
            uint32_t m = (uint32_t)(-min), q = (uint32_t)max;
            amp = m > amp ? m : amp;
            amp = q > amp ? q : amp;
        }
    }
    uint32_t gain = amp ? 32767u * DK_SAMPLE_ZOOM_ONE / amp : DK_SAMPLE_ZOOM_ONE;
    gain = gain < DK_SAMPLE_ZOOM_ONE ? DK_SAMPLE_ZOOM_ONE : gain > 2048 ? 2048 : gain;
    int ph = play_frame < 0 ? -1 : plot_x((uint32_t)play_frame, first, span);
    int ph_top = PLOT_MID,
        ph_bottom = PLOT_MID; /* the lit rows of the playhead's column: the centre line at least */
    for (uint32_t x = 0; any && x < PLOT_WIDTH; x++) {
        int32_t min, max;
        if (!dk_sample_view_column(use_columns, window, peaks, bins, bin_width, have_prev, prev,
                                   pfirst, pspan, pcols, first, span, PLOT_WIDTH, x, &min, &max))
            continue;
        min = dk_sample_view_gain(min, gain);
        max = dk_sample_view_gain(max, gain);
        c->fill_rect(PLOT_LEFT + (int)x, PLOT_MID - max * 13 / 32768, PLOT_LEFT + (int)x,
                     PLOT_MID - min * 13 / 32768, 1);
        if (PLOT_LEFT + (int)x == ph) {
            ph_top = PLOT_MID - max * 13 / 32768 < ph_top ? PLOT_MID - max * 13 / 32768 : ph_top;
            ph_bottom =
                PLOT_MID - min * 13 / 32768 > ph_bottom ? PLOT_MID - min * 13 / 32768 : ph_bottom;
        }
    }
    int ax = plot_x(start_frame, first, span), bx = plot_x(end_frame, first, span);
    if (ax >= 0) {
        c->fill_rect(ax, PLOT_TOP, ax, PLOT_BOTTOM, 0);
        for (int y = PLOT_TOP; y <= PLOT_BOTTOM - 1; y += 2)
            c->fill_rect(y == PLOT_TOP + 2 ? ax + 1 : ax, y, y == PLOT_TOP + 2 ? ax + 1 : ax, y, 1);
    }
    if (bx >= 0) {
        c->fill_rect(bx, PLOT_TOP, bx, PLOT_BOTTOM, 0);
        for (int y = PLOT_TOP + 1; y <= PLOT_BOTTOM; y += 2)
            c->fill_rect(bx, y, bx, y, 1);
        c->fill_rect(bx - 1, PLOT_TOP + 2, bx, PLOT_TOP + 2, 1);
    }
    /* The stock playhead inverts its column: black over the waveform, white elsewhere. */
    if (ph >= 0) {
        c->fill_rect(ph, PLOT_TOP, ph, PLOT_BOTTOM, 1);
        c->fill_rect(ph, ph_top, ph, ph_bottom, 0);
    }
}

void xfade_range_draw(const dk_page_frame *f)
{
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count < XFADE_P_COUNT)
        return;
    unsigned slot = unit(f->word_values[XFADE_P_SAMP]);
    dk_sample_info info;
    int ready = sample_view_update(&xfade_samples, slot, &info, 1);
    uint32_t real = ready == 0 ? info.frames : 0;
    uint32_t frames =
        real ? real : 127; /* no sample: a normalized region with markers and the zero line */
    unsigned ratio = zoom_ratio(page_zoom[f->track]);
    if (real) {
        /* At most one frame per column. */
        uint32_t least = frames < PLOT_WIDTH ? frames : PLOT_WIDTH;
        uint32_t cap = dk_sample_view_fraction(frames, DK_SAMPLE_ZOOM_ONE, least);
        if (ratio > cap)
            ratio = cap;
    }
    unsigned bins = 0;
    const dk_sample_peak *peaks = ready == 0 ? sample_view_peaks(&xfade_samples, &bins) : 0;
    unsigned start_unit = unit(f->word_values[XFADE_P_START]),
             len_unit = unit(f->word_values[XFADE_P_LEN]);
    unsigned end_unit =
        start_unit + len_unit > 127 ? 127 : start_unit + len_unit; /* stock: end = STRT + LEN */
    uint32_t start_word = start_unit << 8;
    /* Entering the page (after page 1 was drawn, or the first draw) resets the active marker to START and
       takes the current words as seen. Then the active marker is the one turned between two page-2 draws
       (START wins when both changed). */
    int edited = 0;
    int entering =
        left_range[f->track] || !last_start[f->track]; /* stored +1: 0 means not seen yet */
    left_range[f->track] = 0;
    if (entering) {
        focus_end[f->track] = 0;
    } else {
        if (start_word + 1 != last_start[f->track]) {
            focus_end[f->track] = 0;
            edited = 1;
        } else if ((len_unit << 8) + 1 != last_end[f->track]) {
            focus_end[f->track] = 1;
            edited = 1;
        }
    }
    last_start[f->track] = start_word + 1;
    last_end[f->track] = (len_unit << 8) + 1;
    uint32_t start_frame = word_frame(frames, start_unit), end_frame = word_frame(frames, end_unit);
    uint32_t anchor = focus_end[f->track] ? end_frame : start_frame;
    uint32_t first, span;
    dk_sample_view_viewport(frames, 0, ratio, PLOT_WIDTH, &first, &span); /* span only */
    /* A zoom or a new sample keeps the active marker at its screen position (a new sample
       starts from the whole-sample view). Then an edited marker pans the view into sight. */
    if (view_frames[f->track] != frames) {
        view_first[f->track] = 0;
        view_span[f->track] = frames;
    }
    if (view_span[f->track] != span || view_frames[f->track] != frames)
        view_first[f->track] =
            dk_sample_view_zoom(frames, view_first[f->track], view_span[f->track], span, anchor);
    if (edited)
        view_first[f->track] = dk_sample_view_follow(frames, view_first[f->track], span, anchor);
    view_frames[f->track] = frames;
    view_span[f->track] = span;
    if (entering && span >= frames)
        view_first[f->track] = 0; /* 1x: fit the whole sample */
    first = view_first[f->track];
    const dk_sample_peak *window = 0;
    unsigned count = 0;
    /* A pixel that covers less than one overview bin needs the detail window; until it is ready the overview is stretched. */
    if (real && span < (frames + DK_SAMPLE_PEAK_BINS - 1) / DK_SAMPLE_PEAK_BINS * PLOT_WIDTH)
        window =
            sample_view_window(&xfade_samples, slot, info.token, first, span, PLOT_WIDTH, &count);
    const dk_sample_peak *prev = 0;
    uint32_t pfirst = 0, pspan = 0;
    unsigned pcols = 0;
    /* Exact window not ready: keep drawing the last ready one (rescaled) where it covers the viewport. */
    if (real && !window)
        prev = sample_view_last_window(&xfade_samples, slot, info.token, &pfirst, &pspan, &pcols);
    page2_top(f, slot, ready);
    page2_plot(&f->canvas, frames, first, span, peaks, bins, window, count, prev, pfirst, pspan,
               pcols, start_frame, end_frame, xfade_playhead_frame(f->track, frames));
    page2_bottom(f, ratio);
}

void xfade_range_event(const dk_page_event *event)
{
    if (event->version != 1 || event->size < sizeof(*event) || event->track >= 16 ||
        event->control != 0)
        return;
    int delta = event->delta;
    if (delta < -16)
        delta = -16;
    if (delta > 16)
        delta = 16;
    int next = page_zoom[event->track] + delta;
    page_zoom[event->track] = next < 0 ? 0 : next > ZOOM_STEPS_MAX ? ZOOM_STEPS_MAX : next;
}
