/* Host test of the SHOT pages and the pool view: region draw, per-token peak failure cache, empty slot and zoom readout. */
#include <assert.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>
#include <dk_glyphs.h>
#include <dk/ui/controls/sample_viewport.h>
#include <dk/platform/playhead.h>
#include <dk/shared/log_kinds.h>
#include <dk/ui/metrics/font_metrics.h>
#include <dk/ui/layout/inset.h>
#include <dk/ui/layout/knob_grid.h>
#include "shot.h"

sample_view shot_samples;

static unsigned queries, current_token = 1;
static int current_state = DK_SAMPLE_READY, available, empty;
static unsigned char bitmap[53][107];
static int start_x = -1, end_x = -1, two_digit_x = -1, range_draw;
static char zoom_label[8];
/* the sample viewport's refusal log (a state that a page did not set up): once for each cause */
void dk_log_event(uint32_t kind, uint32_t flags, const uint32_t *a)
{
    static uint32_t said;
    assert(kind == DK_LOG_VIEWPORT_REFUSED && flags && !(said & (1u << a[0])));
    said |= 1u << a[0];
}
uint32_t dk_stub_columns[DK_STUB_TUNE_FRAMES * 17];
static void dk_stub_columns_init(void)
{
    for (uint32_t i = 0; i < DK_STUB_TUNE_FRAMES; i++)
        dk_stub_columns[i * 17] = (i + 1) << 20;
}
static uint32_t
    tune_column; /* the first column of the last 17 wide blit: frame + 1 in bits 20 and up (the stub tune glyph) */

int32_t dk_sample_pool_status(dk_sample_pool *p, uint32_t i)
{
    (void)p;
    (void)i;
    return current_state;
}
int32_t dk_sample_pool_info(dk_sample_pool *p, uint32_t i, void *out)
{
    (void)p;
    (void)i;
    if (current_state != DK_SAMPLE_READY)
        return DK_SAMPLE_E_NOT_FOUND;
    dk_sample_info value = {48000, 48000, 1, current_token};
    memcpy(out, &value, sizeof(value));
    return 0;
}
/* the position the runtime answers (dk_playhead_position): 1 sounding at play_frame on the pool entry play_slot, 0 silent, negative: no source */
static int32_t play_state;
static uint32_t play_frame, play_slot;
int32_t dk_playhead_position(uint32_t track, uint32_t *frame, uint32_t *slot)
{
    (void)track;
    if (play_state == 1) {
        *frame = play_frame;
        *slot = play_slot;
    }
    return play_state;
}
/* the turn scale the page set while it drew (dk_machine_page_set_turn_scale): the last raw word of each slot and how many calls were made since it was cleared */
static uint32_t turn_scale[8], turn_calls;
int32_t dk_machine_page_set_turn_scale(uint32_t slot, uint32_t raw_per_step)
{
    assert(slot < 8 && raw_per_step >= 1 && raw_per_step <= 256);
    turn_scale[slot] = raw_per_step;
    turn_calls++;
    return 0;
}
static int32_t peaks_error = DK_SAMPLE_E_READ;
int32_t dk_sample_pool_peaks(dk_sample_pool *p, uint32_t i, uint32_t token, void *out, uint32_t cap)
{
    (void)p;
    (void)i;
    assert(token == current_token);
    assert(cap == DK_SAMPLE_PEAK_BINS * sizeof(dk_sample_peak));
    queries++;
    if (!available)
        return peaks_error;
    memset(out, 0, cap);
    return 512;
}
static int window_fail,
    no_detail; /* window_fail: the backing has no window; no_detail: the page said NO DETAIL */
static unsigned window_calls, window_ready_after = 2, window_columns, window_first, window_span;
static int window_hold; /* 1: new windows stay pending */
int32_t dk_sample_pool_peaks_window(dk_sample_pool *pool, uint32_t i, uint32_t token,
                                    uint32_t first, uint32_t frames, uint32_t columns, void *out,
                                    uint32_t cap)
{
    (void)pool;
    (void)i;
    assert(token == current_token && columns == 95 && cap >= columns * sizeof(dk_sample_peak));
    window_calls++;
    if (window_fail)
        return DK_SAMPLE_E_CONTRACT;
    window_first = first;
    window_span = frames;
    window_columns = columns;
    if (window_calls < window_ready_after || window_hold)
        return 0;
    dk_sample_peak *p = (dk_sample_peak *)out;
    for (unsigned k = 0; k < columns; k++) {
        p[k].min = -16384;
        p[k].max = 16384;
    }
    return (int32_t)columns;
}
/* The rectangles of the texts and glyphs drawn while `record` is set (the overlap checks at the end): the real font's advance of each character (the glyph and its spacing), the widest a text can be. */
static int record, real_font;
typedef struct {
    int x, y, w, h;
    char name[16];
} rect_t;
static rect_t rects[16];
static unsigned rect_count;
static int advance_width(const char *s)
{
    int w = 0;
    for (; *s; s++)
        w += dk_font_char_width(0, *s) + DK_FONT_SMALL_SPACING;
    return w;
}
static void note_rect(int x, int y, int w, int h, const char *name)
{
    assert(rect_count < sizeof rects / sizeof rects[0]);
    rects[rect_count] = (rect_t){x, y, w, h, ""};
    strncpy(rects[rect_count].name, name, sizeof rects[0].name - 1);
    rect_count++;
}
static void text(const dk_canvas *self, int32_t x, int32_t y, const char *s)
{
    (void)self;
    if (record)
        note_rect(x, y, advance_width(s), 6, s);
    if (range_draw && y == 47) {
        if (!strcmp(s, "START"))
            assert(x == 3);
        if (!strcmp(s, "END"))
            assert(x == 86);
    }
    if (!strcmp(s, "NO DETAIL"))
        no_detail++;
    if (!strcmp(s, "EMPTY"))
        empty++;
    if (y == 41 && !strcmp(s, "0"))
        start_x = x;
    if (y == 41 && !strcmp(s, "127"))
        end_x = x;
    if (y == 41 && !strcmp(s, "10"))
        two_digit_x = x;
    if (y < 9 && s[0] == 'x') {
        assert(strlen(s) < sizeof(zoom_label));
        strcpy(zoom_label, s);
    }
}
static int32_t text_width(const dk_canvas *self, const char *s)
{
    (void)self;
    if (real_font)
        return advance_width(s);
    return (int32_t)strlen(s) * 4;
}
static void glyph(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x, int32_t y)
{
    (void)self;
    (void)g;
    (void)frame;
    (void)x;
    (void)y;
}
/* a box (dk_canvas_sub) draws text through its parent's `text_in`, glyphs through `blit`, and measures with `text_width_in` and `text_height_in` */
static void text_in(const dk_canvas *self, int32_t x, int32_t y, dk_font font, const char *s)
{
    (void)font;
    text(self, x, y, s);
}
static int32_t text_width_in(const dk_canvas *self, dk_font font, const char *s)
{
    (void)font;
    return text_width(self, s);
}
static int32_t text_height_in(const dk_canvas *self, dk_font font)
{
    (void)self;
    (void)font;
    return 6;
}
static void blit(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h, int32_t x,
                 int32_t y)
{
    (void)self;
    if (record)
        note_rect(x, y, (int)w, (int)h, "glyph");
    /* a sub canvas draws a glyph through `blit`; the tune glyph is the only one 17 wide */
    if (w == 17)
        tune_column = columns[0] >> 20;
}
static void rect(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d, int32_t color)
{
    (void)self;
    if (range_draw && b != 47)
        assert(a >= 0 && c <= 94 && b >= 9 && d <= 39);
    for (int y = b; y <= d; y++)
        for (int x = a; x <= c; x++)
            if (x >= 0 && x < 107 && y >= 0 && y < 53)
                bitmap[y][x] = color != 0;
}

static void invert(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d)
{
    (void)self;
    for (int y = b; y <= d; y++)
        for (int x = a; x <= c; x++)
            if (x >= 0 && x < 107 && y >= 0 && y < 53)
                bitmap[y][x] = !bitmap[y][x];
}
static void frame(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d, int32_t color)
{
    rect(self, a, b, c, b, color);
    rect(self, a, d, c, d, color);
    rect(self, a, b, a, d, color);
    rect(self, c, b, c, d, color);
}

/* Whether two rectangles share a pixel. */
static int meets(const rect_t *a, const rect_t *b)
{
    return a->x < b->x + b->w && b->x < a->x + a->w && a->y < b->y + b->h && b->y < a->y + a->h;
}
/* One draw of the range page: its texts and glyphs must not meet each other (labels, values, the zoom readout and NO DETAIL), and the text inside the plot must lie in the plot's box. */
static void check_no_overlap(const dk_canvas *canvas, const dk_page_state *state, const char *what)
{
    rect_count = 0;
    record = 1;
    shot_range_draw(canvas, state);
    record = 0;
    for (unsigned i = 0; i < rect_count; i++) {
        assert(rects[i].x >= 0 && rects[i].x + rects[i].w <= 107);
        if (!strcmp(rects[i].name,
                    "NO DETAIL")) /* inside the plot's box, rows 9..39 and columns 0..94 */
            assert(rects[i].y >= 9 && rects[i].y + rects[i].h <= 40 &&
                   rects[i].x + rects[i].w <= 95);
        for (unsigned j = i + 1; j < rect_count; j++)
            if (meets(&rects[i], &rects[j])) {
                fprintf(stderr, "%s: %s (%d,%d,%d) meets %s (%d,%d,%d)\n", what, rects[i].name,
                        rects[i].x, rects[i].y, rects[i].w, rects[j].name, rects[j].x, rects[j].y,
                        rects[j].w);
                assert(0);
            }
    }
}

/* The columns of the plot (rows 9..39, x 0..94) that differ between the picture now and the one `base` holds: the playhead's and nothing else. */
static unsigned differing(unsigned char base[53][107], int *first_x)
{
    unsigned n = 0;
    *first_x = -1;
    for (int x = 0; x < 95; x++)
        for (int y = 9; y <= 39; y++)
            if (bitmap[y][x] != base[y][x]) {
                if (*first_x < 0)
                    *first_x = x;
                n++;
                break;
            }
    return n;
}

/* The playhead of the wave page: the line follows the frame between the markers, shows when the voice plays the slot the page shows, and goes with the note. */
static void check_playhead(const dk_canvas *canvas)
{
    static unsigned char quiet[53][107];
    dk_page_state f = {.version = 1,
                       .size = sizeof(f),
                       .track = 15,
                       .word_count = 7,
                       .word_values = {[SHOT_P_START] = 0, [SHOT_P_END] = 127 << 8}};
    int x0, x1;
    current_state = DK_SAMPLE_READY;
    play_state = 0;
    shot_range_draw(canvas, &f);
    shot_range_draw(canvas, &f);
    memcpy(quiet, bitmap, sizeof(quiet));
    /* sounding: a line, and it moves later with the frame */
    play_state = 1;
    play_frame = 12000;
    shot_range_draw(canvas, &f);
    assert(differing(quiet, &x0) == 1 && x0 > 0);
    play_frame = 36000;
    shot_range_draw(canvas, &f);
    assert(differing(quiet, &x1) == 1 && x1 > x0);
    /* the voice plays another entry than the page shows (SMP turned during the note, or locked on the step): no line */
    f.word_values[SHOT_P_SMP] = 1 << 8;
    shot_range_draw(canvas, &f);
    assert(differing(quiet, &x0) == 0);
    /* the page shows the entry the voice plays: the line comes, also after a lock on another slot */
    play_slot = 1;
    shot_range_draw(canvas, &f);
    assert(differing(quiet, &x0) == 1);
    play_slot = 0;
    /* a negative status (no source) is silence */
    play_state = DK_PLAYHEAD_NO_SOURCE;
    shot_range_draw(canvas, &f);
    assert(differing(quiet, &x0) == 0);
    /* the note ended: no line; a note that plays the slot shown now shows one */
    play_state = 0;
    shot_range_draw(canvas, &f);
    assert(differing(quiet, &x0) == 0);
    play_state = 1;
    play_slot = 1;
    shot_range_draw(canvas, &f);
    assert(differing(quiet, &x0) == 1);
    /* a frame outside the markers: no line */
    play_state = 0;
    shot_range_draw(canvas, &f);
    f.word_values[SHOT_P_END] = 64 << 8; /* about frame 24000 */
    shot_range_draw(canvas, &f);
    memcpy(quiet, bitmap, sizeof(quiet));
    play_state = 1;
    play_frame = 36000;
    shot_range_draw(canvas, &f);
    assert(differing(quiet, &x0) == 0);
    play_frame = 6000;
    shot_range_draw(canvas, &f);
    assert(differing(quiet, &x0) == 1);
    /* END before START: the rail (the plot's last row) and the playhead cover the piece between them, which the voice plays */
    play_state = 0;
    shot_range_draw(canvas, &f);
    unsigned char rail[95];
    memcpy(rail, bitmap[39], sizeof(rail));
    f.word_values[SHOT_P_START] = 64 << 8;
    f.word_values[SHOT_P_END] = 0;
    shot_range_draw(canvas, &f);
    assert(rail[20] == 1 && memcmp(rail, bitmap[39], sizeof(rail)) == 0);
    memcpy(quiet, bitmap, sizeof(quiet));
    play_state = 1;
    play_frame = 36000;
    shot_range_draw(canvas, &f);
    assert(differing(quiet, &x0) == 0);
    play_frame = 6000;
    shot_range_draw(canvas, &f);
    assert(differing(quiet, &x0) == 1);
    play_state = 0;
}

/* A loop that uses LOOP and XFD draws them; an old loop draws as if both were 0. */
static void check_loop_points(const dk_canvas *canvas)
{
    static unsigned char plain[53][107];
    dk_page_state f = {.version = 1,
                       .size = sizeof(f),
                       .track = 14,
                       .word_count = 7,
                       .word_values = {[SHOT_P_END] = 127 << 8, [SHOT_P_PLAY] = 2 << 8}};
    int x;
    current_state = DK_SAMPLE_UNUSED;
    shot_range_draw(canvas, &f);
    memcpy(plain, bitmap, sizeof(plain));
    f.word_values[SHOT_P_LOOP] = 64 << 8;
    f.word_values[SHOT_P_XFD] = 127 << 8;
    shot_range_draw(canvas, &f);
    assert(memcmp(plain, bitmap, sizeof(plain)) == 0);
    /* the same words with the new FWD loop: the loop start stands in the middle, and its name and XFD's are on the label row */
    f.word_values[SHOT_P_PLAY] = 7 << 8;
    rect_count = 0;
    record = 1;
    shot_range_draw(canvas, &f);
    record = 0;
    (void)
        x; /* the loop start at unit 64 of 127 is column 47: a line that the old loop did not draw, and the rail begins there */
    assert(!plain[20][47] && !plain[21][47] && (bitmap[20][47] || bitmap[21][47]));
    assert(plain[39][20] && !bitmap[39][20] && bitmap[39][70]);
    unsigned named = 0;
    for (unsigned i = 0; i < rect_count; i++)
        named += !strcmp(rects[i].name, "LOOP") || !strcmp(rects[i].name, "XFD");
    assert(named == 2);
    check_no_overlap(canvas, &f, "loop points");
}

int main(void)
{
    /* the stub glyphs of the slot and the zoom are read by pages.c only: name them here against the unused-variable warning */
    (void)dk_glyph_play_slot;
    (void)dk_glyph_play_zoom;
    dk_stub_columns_init();
    shot_range_init();
    {
        /* the glue: an uninitialised state is refused and reads as a zero view; the frame window's column rule is 32-bit and exact at both ends */
        dk_sample_viewport raw = {{0}};
        dk_sample_viewport_in in = {48000, 95, 0, 48000};
        dk_sample_viewport_out view = {{1, 1, 1}, 1, 1, 1};
        assert(dk_sample_viewport_sync(&raw, &in, &view) == DK_SAMPLE_VIEWPORT_E_UNINIT);
        assert(view.window.span == 0 && view.ratio_q8 == 0);
        assert(dk_sample_viewport_init(&raw) == 0 &&
               dk_sample_viewport_sync(&raw, &in, &view) == 0);
        assert(view.window.span == 48000);
        dk_frame_window w = {0, 33554431u, 95};
        assert(dk_frame_window_column(&w, 33554431u) == 94 && dk_frame_window_column(&w, 0) == 0);
        dk_frame_window one = {5, 0, 95};
        assert(dk_frame_window_column(&one, 6) == 94 && dk_frame_window_frame(&one, 95) == 6);
    }
    static int pool_token;
    dk_canvas canvas = {.width = 107,
                        .height = 53,
                        .text = text,
                        .fill_rect = rect,
                        .invert_rect = invert,
                        .frame_rect = frame,
                        .text_width = text_width,
                        .glyph = glyph,
                        .blit = blit,
                        .text_in = text_in,
                        .text_width_in = text_width_in,
                        .text_height_in = text_height_in};
    dk_page_state f = {.version = 1,
                       .size = sizeof(f),
                       .track = 0,
                       .params = {[7] = 127 << 8},
                       .word_count = 7,
                       .word_values = {[2] = 127 << 8}};
    sample_view_init(&shot_samples, (dk_sample_pool *)&pool_token);
    range_draw = 1;
    check_loop_points(&canvas);
    current_state = DK_SAMPLE_READY;
    queries = 0;
    shot_range_draw(&canvas, &f);
    shot_range_draw(&canvas, &f);
    assert(queries == 1 && bitmap[24][50] == 1); /* no peaks: the zero line */
    /* Values are centred under their knobs (canvas 13.5 and 92.5): "0" is 4 wide, "127" is 13 wide. */
    assert(start_x == 12 && end_x == 86);
    /* Wide origin x17 preserves global E/H value positions x33/x105. */
    for (int y = 0; y < 53; y++)
        for (int x = 0; x < 107; x++)
            if ((y < 9 || y > 39 || x > 94) && y != 47)
                assert(bitmap[y][x] == 0);
    /* "10" is 3 + 4 + 1 = 8 wide, centred on 13.5: floor((27 - 7) / 2) = 10. */
    f.word_values[SHOT_P_START] = 10 << 8;
    shot_range_draw(&canvas, &f);
    assert(two_digit_x == 10);
    f.word_values[SHOT_P_START] = 0;
    /* Another slot cannot cause this failed generation to be retried. */
    f.word_values[0] = 1 << 8;
    current_token = 2;
    shot_range_draw(&canvas, &f);
    f.word_values[0] = 0;
    current_token = 1;
    shot_range_draw(&canvas, &f);
    assert(queries == 2);
    available = 1;
    current_token = 3;
    shot_range_draw(&canvas, &f);
    shot_range_draw(&canvas, &f);
    unsigned bins = 0;
    assert(queries == 3 && sample_view_peaks(&shot_samples, &bins) != 0 && bins == 512);
    current_state = DK_SAMPLE_UNUSED;
    shot_range_draw(&canvas, &f);
    /* The range-cell guard covers the range page only: the controls page draws outside it. */
    range_draw = 0;
    shot_controls_draw(&canvas, &f);
    /* The page passes the tune widget (value - 64) * the step the service reports, in eighths of a semitone; the stub glyph has a frame for each eighth (frame = eighths + 192, column
       frame + 1), so the column shows what the page passed, not the widget's frame mapping (the widget's own stories cover that). */
    f.word_values[SHOT_P_PITCH] = 65 << 8;
    f.word_steps[SHOT_P_PITCH] = 8; /* a stock TUNE slot: one semitone is 8 eighths */
    /* the dot's own pixel on the canvas: the tune knob box of the first cell of the grid the page lays out */
    dk_sub_canvas grid = dk_layout_inset(&canvas, -1, 0, 0, 0);
    dk_sub_canvas cells[4];
    dk_layout_knob_grid(&grid.canvas, 0, 4, cells);
    int dot_x = grid.x + cells[0].x + DK_KNOB_BOX_X + SHOT_TUNE_DOT_X;
    int dot_y = grid.y + cells[0].y + SHOT_TUNE_DOT_Y;
    memset(bitmap, 0, sizeof(bitmap));
    shot_controls_draw(&canvas, &f);
    assert(tune_column == 8 + 192 + 1);
    assert(bitmap[dot_y][dot_x] == 0); /* a whole semitone: no fraction dot */
    f.word_steps[SHOT_P_PITCH] = 3;    /* the module's own knob: 3 eighths for each unit */
    memset(bitmap, 0, sizeof(bitmap));
    shot_controls_draw(&canvas, &f);
    assert(tune_column == 3 + 192 + 1);
    assert(bitmap[dot_y][dot_x] == 1); /* 3 eighths: between semitones */
    f.word_values[SHOT_P_PITCH] = 40 << 8;
    f.word_steps[SHOT_P_PITCH] = 8;
    shot_controls_draw(&canvas, &f);
    assert(tune_column == -24 * 8 + 192 + 1);
    f.word_values[SHOT_P_PITCH] = 125 << 8;
    f.word_steps[SHOT_P_PITCH] = 3;
    shot_controls_draw(&canvas, &f);
    assert(tune_column == 61 * 3 + 192 + 1);
    /* A service older than machines 0.12.1 sends a state without word_steps (size below sizeof): the page draws nothing, it never reads the missing words. */
    tune_column = 0;
    f.size = offsetof(dk_page_state, word_steps);
    shot_controls_draw(&canvas, &f);
    assert(tune_column == 0);
    f.size = sizeof(f);
    f.word_values[SHOT_P_PITCH] = 0;
    f.word_steps[SHOT_P_PITCH] = 0;
    range_draw = 1;
    shot_range_draw(
        &canvas,
        &f); /* the controls draws above left their own bitmap: draw the range page again, still with no sample (UNUSED) */
    /* The last draw had no sample (UNUSED): the zero line and no peaks. */
    assert(empty == 0 && sample_view_peaks(&shot_samples, &bins) == 0 && bins == 0 &&
           bitmap[24][50] == 1);
    current_state = DK_SAMPLE_READY;
    current_token = 4;
    shot_range_draw(&canvas, &f);
    assert(queries == 4);
    /* Zoom is observed in the readout beside the zoom icon (text at the top). */
    dk_input_event event = {.kind = DK_INPUT_ENCODER, .control = 0, .delta = 1, .coarse = 0};
    /* One detent is one step of 2^(1/8); a delta clamps to 16 steps per event. */
    shot_range_input(&event, &f);
    shot_range_draw(&canvas, &f);
    assert(!strcmp(zoom_label, "x1.1"));
    event.delta = 1000;
    shot_range_input(&event, &f);
    shot_range_draw(&canvas, &f);
    assert(!strcmp(zoom_label, "x4.4"));
    event.delta = -1000;
    shot_range_input(&event, &f);
    event.delta = -1000;
    shot_range_input(&event, &f);
    shot_range_draw(&canvas, &f);
    assert(!strcmp(zoom_label, "x1.0"));
    /* No window is requested at 1x or 4.4x (a pixel covers more than one overview bin). */
    assert(window_calls == 0);
    /* Another control or a key event leaves the zoom unchanged. */
    event.delta = 1;
    event.control = 1;
    shot_range_input(&event, &f);
    shot_range_draw(&canvas, &f);
    assert(!strcmp(zoom_label, "x1.0"));
    event.control = 0;
    event.kind = DK_INPUT_KEY;
    shot_range_input(&event, &f);
    shot_range_draw(&canvas, &f);
    assert(!strcmp(zoom_label, "x1.0"));
    /* whole sample: a column is 342 raw words, so the step stays a whole unit (256) */
    assert(turn_scale[SHOT_WAVE_SLOT_START] == 256 && turn_scale[SHOT_WAVE_SLOT_LOOP] == 256 &&
           turn_scale[SHOT_WAVE_SLOT_END] == 256);
    /* the first page sets none */
    turn_calls = 0;
    range_draw = 0;
    shot_controls_draw(&canvas, &f);
    range_draw = 1;
    assert(turn_calls == 0);
    /* Deep zoom (40 steps = 32x) asks for a 95-column window of the viewport at START. */
    event.kind = DK_INPUT_ENCODER;
    event.delta = 16;
    shot_range_input(&event, &f);
    shot_range_input(&event, &f);
    event.delta = 8;
    shot_range_input(&event, &f);
    memset(bitmap, 0, sizeof(bitmap));
    shot_range_draw(&canvas, &f);
    assert(!strcmp(zoom_label, "x32") && window_calls == 1);
    /* the knobs of START (position 4) and END (7) step about one column: 0x7f00 over 32 and 95 columns is 10 raw words, so a click moves the marker by about a column and keeps the low byte */
    assert(turn_scale[SHOT_WAVE_SLOT_START] == 10 && turn_scale[SHOT_WAVE_SLOT_END] == 10);
    assert(window_columns == 95 && window_first == 0 && window_span == 1500);
    assert(bitmap[18][50] == 0); /* pending: the zeroed overview is stretched */
    shot_range_draw(&canvas, &f);
    assert(window_calls == 2 && bitmap[18][50] == 1 && bitmap[30][50] == 1);
    /* One more detent whose window stays pending: the previous detail (not the zeroed overview) is drawn. */
    window_hold = 1;
    event.delta = 1;
    shot_range_input(&event, &f);
    memset(bitmap, 0, sizeof(bitmap));
    shot_range_draw(&canvas, &f);
    assert(window_span < 1500 && bitmap[18][50] == 1 && bitmap[30][50] == 1);
    event.delta = -1;
    shot_range_input(&event, &f);
    window_hold = 0;
    shot_range_draw(&canvas, &f);
    assert(window_span == 1500);
    /* Zoom is anchored on the active marker (START by default, frame 0): first stays 0.
       Step 41 is ratio 279 << 5 = 8928, span = 48000 * 256 / 8928 = 1376 (5 * 256 + 96). */
    event.delta = 1;
    shot_range_input(&event, &f);
    shot_range_draw(&canvas, &f);
    assert(window_span == 1376 && window_first == 0);
    event.delta = -1;
    shot_range_input(&event, &f);
    shot_range_draw(&canvas, &f);
    assert(window_span == 1500 && window_first == 0);
    /* START turned to unit 10 (frame 48000 * 2560 / 32512 = 3779.5, rounded as the voice rounds: 3780) is right of the view [0, 1500]: the view moved by more than its own size, so START is centred: first = 3780 - 750. */
    f.word_values[SHOT_P_START] = 10 << 8;
    shot_range_draw(&canvas, &f);
    assert(window_first == 3030);
    /* One detent in: START is at offset 750 of 1500, so offset = 750 * 1376 / 1500 = 688 in the new view: first = 3780 - 688 = 3092. */
    event.delta = 1;
    shot_range_input(&event, &f);
    shot_range_draw(&canvas, &f);
    assert(window_span == 1376 && window_first == 3092);
    /* One detent out: offset 688 of 1376 gives 688 * 1500 / 1376 = 750: first = 3030. */
    event.delta = -1;
    shot_range_input(&event, &f);
    shot_range_draw(&canvas, &f);
    assert(window_span == 1500 && window_first == 3030);
    /* START one click up inside the view does not pan; a fine word (low byte) moves the marker: unit 10 and 0xff of it is a later frame (48000 * 2815 / 32512 = 4156). */
    f.word_values[SHOT_P_START] = (10 << 8) | 0xff;
    shot_range_draw(&canvas, &f);
    assert(window_first == 3030);
    f.word_values[SHOT_P_START] = 10 << 8;
    shot_range_draw(&canvas, &f);
    /* END turned to unit 64 (frame 48000 * 16384 / 32512 = 24189) is far right of the view: END is active and centred, first = 24189 - 750 = 23439. */
    f.word_values[SHOT_P_END] = 64 << 8;
    shot_range_draw(&canvas, &f);
    assert(window_first == 23439);
    /* One detent in keeps END's place: offset 750 of 1500 gives 688 of 1376, first = 24189 - 688 = 23501. */
    event.delta = 1;
    shot_range_input(&event, &f);
    shot_range_draw(&canvas, &f);
    assert(window_span == 1376 && window_first == 23501);
    /* END to unit 63 (frame 23811) lies inside [23501, 24877]: the view does not pan. */
    f.word_values[SHOT_P_END] = 63 << 8;
    shot_range_draw(&canvas, &f);
    assert(window_first == 23501);
    /* END a little past the right edge (word 0x4226, frame 25001: 124 past 24877, less than a view) scrolls the view by that distance, END staying at the right edge: first = 25001 - 1376. */
    f.word_values[SHOT_P_END] = 0x4226;
    shot_range_draw(&canvas, &f);
    assert(window_first == 23625);
    f.word_values[SHOT_P_END] = 63 << 8;
    shot_range_draw(&canvas, &f);
    /* Entering page 2 after page 1 was drawn: END changed meanwhile is no turn. START is the active marker and is brought into the view (it is outside it: the view sits at END), so the
       view is centred on START; START's value is underlined (canvas row 47, between the value row and the label row). "10" is 8 wide at x10..17; "127" is 13 wide at x86..98. */
    range_draw = 0;
    shot_controls_draw(&canvas, &f);
    range_draw = 1;
    f.word_values[SHOT_P_END] = 127 << 8;
    memset(bitmap, 0, sizeof(bitmap));
    shot_range_draw(&canvas, &f);
    assert(window_first == 3092);
    for (int x = 10; x <= 17; x++)
        assert(bitmap[47][x] == 1);
    for (int x = 86; x <= 98; x++)
        assert(bitmap[47][x] == 0);
    /* END turned between two consecutive page-2 draws makes END active: its value "64" (9 wide, x88..96) is underlined. */
    f.word_values[SHOT_P_END] = 64 << 8;
    memset(bitmap, 0, sizeof(bitmap));
    shot_range_draw(&canvas, &f);
    for (int x = 88; x <= 96; x++)
        assert(bitmap[47][x] == 1);
    for (int x = 10; x <= 17; x++)
        assert(bitmap[47][x] == 0);
    /* A hardware photo at 95 columns, zoom x8, START unit 36 (frame 48000 * 9216 / 32512 = 13606) and END unit 127 (frame 48000) showed the END arrow at the right and no START line or
       arrow. The cause was the entry: the old page kept the last view, so after END was turned last (the view at the right end) and START was set on page 1, entering page 2 made START the
       active marker without bringing it into view; START sat left of the view as an arrow at the top-left corner, drawn in white over a loud waveform, where it cannot be told apart.
       The page now brings START into view on entry. Both orders, on tracks with a view of their own: */
    dk_page_state g = f;
    for (unsigned track = 1; track <= 2; track++) {
        g.track = track;
        g.word_values[SHOT_P_START] = 0;
        g.word_values[SHOT_P_END] = 127 << 8;
        range_draw = 0;
        shot_controls_draw(&canvas, &g);
        range_draw = 1;
        shot_range_draw(&canvas, &g);
        event.delta = 16;
        shot_range_input(&event, &g);
        event.delta = 8;
        shot_range_input(&event, &g);
        shot_range_draw(&canvas, &g);
        assert(!strcmp(zoom_label, "x8.0") && window_span == 6000);
        if (track == 1) {
            /* START turned last: its line is drawn, END is an arrow at the right. */
            g.word_values[SHOT_P_START] = 36 << 8;
            memset(bitmap, 0, sizeof(bitmap));
            shot_range_draw(&canvas, &g);
            assert(window_first <= 13606 && 13606 - window_first <= 6000);
            unsigned x = (13606 - window_first) * 94 / 6000;
            assert(bitmap[24][x] == 1 && bitmap[24][x - 1] == 0 && bitmap[24][x + 1] == 0);
            assert(bitmap[37][92] == 1 && bitmap[37][94] == 1); /* the END arrow's middle row */
        } else {
            /* END turned last: the view is at the right end, END's line is at the right edge and START (left of the view) is an arrow at the top-left corner. */
            g.word_values[SHOT_P_END] = 126 << 8;
            shot_range_draw(&canvas, &g);
            g.word_values[SHOT_P_END] = 127 << 8;
            memset(bitmap, 0, sizeof(bitmap));
            shot_range_draw(&canvas, &g);
            assert(window_first == 42000);
            assert(bitmap[24][94] == 1 && bitmap[24][93] == 0);
            g.word_values[SHOT_P_START] = 36 << 8;
            /* Page 1 and back: START is the active marker again and in view; its line is drawn, END is an arrow. */
            range_draw = 0;
            shot_controls_draw(&canvas, &g);
            range_draw = 1;
            memset(bitmap, 0, sizeof(bitmap));
            shot_range_draw(&canvas, &g);
            assert(window_first <= 13606 && 13606 - window_first <= 6000);
            unsigned x = (13606 - window_first) * 94 / 6000;
            assert(bitmap[24][x] == 1 && bitmap[24][x - 1] == 0 && bitmap[24][x + 1] == 0);
        }
    }
    /* A window the backing cannot serve is said on the page (the samples service logs it), not drawn as a flat line; one that answers again clears it. */
    window_fail = 1;
    no_detail = 0;
    shot_range_draw(&canvas, &f);
    assert(no_detail == 1);
    window_fail = 0;
    shot_range_draw(&canvas, &f);
    assert(no_detail == 1);
    /* A backing that answers E_CHANGED (the overview is another entry's, a recount is queued) or E_BUSY is asked again at the next draw; a hard error stays cached for the token. */
    available = 0;
    current_token = 9;
    unsigned before = queries;
    peaks_error = DK_SAMPLE_E_CHANGED;
    shot_range_draw(&canvas, &f);
    shot_range_draw(&canvas, &f);
    assert(queries == before + 2);
    peaks_error = DK_SAMPLE_E_BUSY;
    shot_range_draw(&canvas, &f);
    assert(queries == before + 3);
    peaks_error = DK_SAMPLE_E_READ;
    shot_range_draw(&canvas, &f);
    shot_range_draw(&canvas, &f);
    assert(queries == before + 4);
    /* Values, labels and the zoom readout do not meet at any value or zoom, with the real font's widest advance: every START and END from 0 to 127 (the widest is 127), then every zoom step up to the largest readout (xMAX), on a track of its own. */
    real_font = 1;
    current_state = DK_SAMPLE_READY;
    available = 1;
    current_token = 30;
    dk_page_state z = f;
    z.track = 5;
    z.word_values[SHOT_P_START] = 0;
    z.word_values[SHOT_P_END] = 127 << 8;
    for (unsigned a = 0; a < 128; a += (a < 12 || a > 120) ? 1 : 7)
        for (unsigned b = 0; b < 128; b += (b < 12 || b > 120) ? 1 : 7) {
            z.word_values[SHOT_P_START] = (int32_t)(a << 8);
            z.word_values[SHOT_P_END] = (int32_t)(b << 8);
            check_no_overlap(&canvas, &z, "values");
        }
    z.word_values[SHOT_P_START] = 127 << 8;
    z.word_values[SHOT_P_END] = 127 << 8;
    event.kind = DK_INPUT_ENCODER;
    event.control = 0;
    event.delta = 1;
    for (unsigned step = 0; step < 200; step++) {
        shot_range_input(&event, &z);
        check_no_overlap(&canvas, &z, "zoom");
    }
    /* NO DETAIL, at the deepest zoom the backing has no window for: inside the plot, away from the labels. */
    window_fail = 1;
    rect_count = 0;
    record = 1;
    no_detail = 0;
    shot_range_draw(&canvas, &z);
    record = 0;
    assert(no_detail == 1);
    check_no_overlap(&canvas, &z, "no detail");
    window_fail = 0;
    real_font = 0;
    check_playhead(&canvas);
    return 0;
}
