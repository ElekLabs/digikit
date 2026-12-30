/* Checks the waveform component and its parts: <dk/sample/frame_window.h> (the one frame-to-column rule), the peaks widget (sources of a column, the display gain, the zero line), the range markers (lines, triangles,
   arrows, the rail, the loop start), the hatched parts, the playhead (one inverted column) and the status classes of the composition. Drawing stays in the box. One program, one process. */
#include <assert.h>
#include <string.h>
#include <dk/sample/frame_window.h>
#include <dk/ui/components/waveform.h>

enum { W = 95, H = 31, MID = 15, LOUD = 32767 };
static unsigned char bm[H][W];
static int text_calls, text_x, text_y;
static char text_s[16];

static void fill(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d, int32_t color)
{
    (void)self;
    assert(a >= 0 && c < W && b >= 0 && d < H && a <= c &&
           b <= d); /* every write is inside the box */
    for (int y = b; y <= d; y++)
        for (int x = a; x <= c; x++)
            bm[y][x] = color != 0;
}
static void text(const dk_canvas *self, int32_t x, int32_t y, const char *s)
{
    (void)self;
    text_calls++;
    text_x = x;
    text_y = y;
    strcpy(text_s, s);
}
static int32_t text_width(const dk_canvas *self, const char *s)
{
    (void)self;
    return (int32_t)strlen(s) * 4;
}
static void invert(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d)
{
    (void)self;
    assert(a >= 0 && c < W && b >= 0 && d < H && a <= c && b <= d);
    for (int y = b; y <= d; y++)
        for (int x = a; x <= c; x++)
            bm[y][x] = !bm[y][x];
}
static int32_t text_height(const dk_canvas *self, dk_font font)
{
    (void)self;
    (void)font;
    return 6;
}
static const dk_canvas canvas = {.width = W,
                                 .height = H,
                                 .fill_rect = fill,
                                 .invert_rect = invert,
                                 .text = text,
                                 .text_width = text_width,
                                 .text_height_in = text_height};

static dk_sample_peak flat[512], loud[512], zero[512];
static void init_peaks(void)
{
    for (unsigned i = 0; i < 512; i++) {
        flat[i].min = -16000;
        flat[i].max = 16000;
        loud[i].min = -32768;
        loud[i].max = LOUD;
        zero[i].min = zero[i].max = 0;
    }
}
static dk_waveform_view view(const dk_sample_peak *peaks, uint32_t frames, uint32_t first,
                             uint32_t span, uint32_t start, uint32_t end)
{
    dk_waveform_view v = dk_waveform_view_make();
    v.status = DK_WAVEFORM_READY;
    v.frames = frames;
    v.window.first = first;
    v.window.span = span;
    v.window.columns = W;
    v.start_frame = start;
    v.end_frame = end;
    v.overview = peaks;
    v.bins = peaks ? 512 : 0;
    return v;
}
static void draw(const dk_waveform_view *v, const dk_waveform_style *s)
{
    memset(bm, 0, sizeof bm);
    text_calls = 0;
    dk_waveform_draw(&canvas, v, s);
}
static void copy(unsigned char out[H][W])
{
    memcpy(out, bm, sizeof bm);
}

static void check_arrows(void)
{
    /* View [10000, 10800): START (0) is left of it, END (51200) right of it: arrows at the flag rows, pointing outwards, no marker lines. */
    dk_waveform_view v = view(zero, 51200, 10000, 800, 0, 51200);
    draw(&v, 0);
    assert(bm[0][2] == 1 && bm[0][1] == 0 && bm[0][0] == 0);
    assert(bm[1][1] == 1 && bm[1][0] == 0);
    assert(bm[2][0] == 1 && bm[2][1] == 1 && bm[2][2] == 1 && bm[2][3] == 0);
    assert(bm[4][2] == 1 && bm[4][1] == 0);
    assert(bm[28][92] == 1 && bm[28][93] == 1 && bm[28][94] == 1 && bm[28][91] == 0);
    assert(bm[26][92] == 1 && bm[26][93] == 0);
    for (int y = 8; y < 14; y++)
        assert(bm[y][0] == 0 && bm[y][W - 1] == 0);
}

/* The mark must stand out of a full-scale waveform: a clear pixel on each side of a line, a clear ring round a flag and an arrow. */
static int ring_clear(int x0, int y0, int x1, int y1)
{
    for (int y = y0 - 1; y <= y1 + 1; y++)
        for (int x = x0 - 1; x <= x1 + 1; x++) {
            int inside = x >= x0 && x <= x1 && y >= y0 && y <= y1;
            if (!inside && x >= 0 && x < W && y >= 0 && y < H && bm[y][x])
                return 0;
        }
    return 1;
}
static void check_marks_over_loud_audio(void)
{
    /* both markers in view: START (active, solid) at column 23, END (dotted) at column 70 */
    dk_waveform_view v = view(loud, 48000, 0, 48000, 12000, 36000);
    draw(&v, 0);
    for (int y = 8; y < 23; y++) {
        assert(bm[y][23] == 1 && bm[y][22] == 0 && bm[y][24] == 0);
        assert(bm[y][70] == (y % 2 == 0) && bm[y][69] == 0 && bm[y][71] == 0);
    }
    /* START's triangle points right from the top of its line, END's left, one row above the rail, each with a clear ring */
    assert(bm[0][23] == 1 && bm[2][25] == 1 && bm[2][26] == 0 && bm[0][24] == 0 && bm[2][22] == 0);
    assert(bm[25][70] == 1 && bm[27][68] == 1 && bm[27][67] == 0 && bm[29][69] == 0 &&
           bm[27][71] == 0);
    assert(bm[30][23] == 1 && bm[30][47] == 1 && bm[30][70] == 1 && bm[29][47] == 0); /* the rail */
    /* the active marker is the other one: START dotted, END solid */
    v.active = DK_RANGE_END;
    draw(&v, 0);
    assert(bm[10][70] == 1 && bm[11][70] == 1 && bm[10][23] == 1 && bm[11][23] == 0);
    /* both outside the view, over full-scale audio: arrows with a clear ring */
    v = view(loud, 48000, 10000, 20000, 2000, 46000);
    draw(&v, 0);
    assert(bm[2][0] == 1 && ring_clear(0, 0, 2, 4));
    assert(bm[28][94] == 1 && ring_clear(92, 26, 94, 30));
    /* markers on the two edges of the view keep their lines and triangles inside the box (fill asserts it) */
    v = view(loud, 48000, 0, 48000, 0, 48000);
    draw(&v, 0);
    assert(bm[10][0] == 1 && bm[2][2] == 1 && bm[27][92] == 1 && bm[11][94] == 0);
}

static void check_loop_start(void)
{
    /* START column 0, loop start 47 (active), END 94: the loop start's triangle points into the loop and the rail joins it to END */
    uint32_t loop = 24000;
    dk_waveform_view v = view(zero, 48000, 0, 48000, 0, 48000);
    v.status = DK_WAVEFORM_EMPTY;
    v.loop_frame = &loop;
    v.active = DK_RANGE_LOOP;
    draw(&v, 0);
    assert(bm[10][47] == 1 && bm[11][47] == 1 && bm[27][49] == 1 && bm[27][45] == 0);
    assert(bm[30][60] == 1 && bm[30][20] == 0);
    /* LOOP and END outside the view on the same side: one arrow, for both */
    loop = 40000;
    v = view(loud, 48000, 0, 20000, 5000, 46000);
    v.loop_frame = &loop;
    draw(&v, 0);
    assert(bm[28][94] == 1 && bm[26][92] == 1 && bm[25][94] == 0);
    /* END before the loop start: no rail, and the two triangles turn outwards */
    loop = 36000;
    v = view(zero, 48000, 0, 48000, 0, 12000);
    v.status = DK_WAVEFORM_EMPTY;
    v.loop_frame = &loop;
    draw(&v, 0);
    assert(bm[30][47] == 0 && bm[27][25] == 1 && bm[27][68] == 1);
}

/* The lit pixels of column x. */
static int lit(int x)
{
    int n = 0;
    for (int y = 0; y < H; y++)
        n += bm[y][x];
    return n;
}

static void check_hatches(void)
{
    dk_peaks_view p = dk_peaks_view_make();
    p.frames = 9400;
    p.window.span = 9400;
    p.window.columns = W;
    p.overview = loud;
    p.bins = 512;
    memset(bm, 0, sizeof bm);
    dk_peaks_draw(&canvas, &p, 0);
    int whole = lit(30);
    /* a part over columns 20 to 40, full height at its end: column 20 is whole, column 40 half dark, column 30 between */
    dk_peaks_hatch part = {2000, 4000, DK_PEAKS_SIDE_END};
    p.hatches = &part;
    p.hatch_count = 1;
    memset(bm, 0, sizeof bm);
    dk_peaks_draw(&canvas, &p, 0);
    assert(lit(19) == whole && lit(20) == whole && lit(41) == whole);
    assert(lit(40) < lit(30) && lit(30) < whole && lit(40) >= whole / 2);
    /* the other side mirrors it */
    part.side = DK_PEAKS_SIDE_FIRST;
    memset(bm, 0, sizeof bm);
    dk_peaks_draw(&canvas, &p, 0);
    assert(lit(40) == whole && lit(20) < lit(30) && lit(30) < whole);
    /* a part of two columns is hatched, one under a column is not */
    part = (dk_peaks_hatch){2000, 2200, DK_PEAKS_SIDE_END};
    memset(bm, 0, sizeof bm);
    dk_peaks_draw(&canvas, &p, 0);
    assert(lit(22) < whole && lit(23) == whole);
    part.end = 2001;
    memset(bm, 0, sizeof bm);
    dk_peaks_draw(&canvas, &p, 0);
    for (int x = 0; x < W; x++)
        assert(lit(x) == whole);
    /* a part that begins left of the window keeps the slope it has in the sample: the window from 3000 shows its second half */
    p.window.first = 3000;
    p.window.span = 4700;
    part = (dk_peaks_hatch){2000, 4000, DK_PEAKS_SIDE_END};
    memset(bm, 0, sizeof bm);
    dk_peaks_draw(&canvas, &p, 0);
    assert(lit(0) < whole && lit(20) < lit(0) && lit(21) == whole);
}

/* A view of the size before the loop start and the hatches: what lies behind it is not read. */
static void check_older_views(void)
{
    unsigned char plain[H][W];
    uint32_t loop = 24000;
    dk_peaks_hatch part = {1000, 40000, DK_PEAKS_SIDE_END};
    dk_waveform_view v = view(loud, 48000, 0, 48000, 4800, 43200);
    draw(&v, 0);
    copy(plain);
    v.loop_frame = &loop;
    v.hatches = &part;
    v.hatch_count = 1;
    v.size = DK_WAVEFORM_VIEW_SIZE_V1;
    draw(&v, 0);
    assert(memcmp(plain, bm, sizeof bm) == 0);
}

static void check_playhead(void)
{
    unsigned char before[H][W];
    uint32_t at = 24000;
    dk_waveform_view v = view(loud, 48000, 0, 48000, 4800, 43200);
    draw(&v, 0);
    copy(before);
    v.playhead = &at;
    draw(&v, 0);
    /* one column wide at column 47, the full height, inverted: dark where the waveform was lit, lit where it was clear; every other column is as before */
    for (int y = 0; y < H; y++) {
        assert(bm[y][47] == !before[y][47]);
        assert(memcmp(&before[y][0], &bm[y][0], 47) == 0);
        assert(memcmp(&before[y][48], &bm[y][48], W - 48) == 0);
    }
    /* over empty space it is a lit line, with nothing cleared round it */
    v = view(zero, 48000, 0, 48000, 0, 48000);
    v.status = DK_WAVEFORM_EMPTY;
    v.playhead = &at;
    draw(&v, 0);
    assert(bm[3][47] == 1 && bm[3][46] == 0 && bm[3][48] == 0);
    /* outside the view or absent: nothing is drawn */
    v = view(loud, 48000, 30000, 10000, 4800, 43200);
    at = 24000;
    draw(&v, 0);
    copy(before);
    v.playhead = &at;
    draw(&v, 0);
    assert(memcmp(before, bm, sizeof bm) == 0);
    v = view(loud, 48000, 0, 48000, 4800, 43200);
    at = 48000; /* the last frame of the view is inside */
    v.playhead = &at;
    draw(&v, 0);
    copy(before);
    v.playhead = 0;
    draw(&v, 0);
    assert(bm[10][94] == !before[10][94] && bm[10][93] == before[10][93]);
    /* a canvas with no invert_rect draws no playhead; a wider style widens it */
    dk_canvas bare = canvas;
    bare.invert_rect = 0;
    memset(bm, 0, sizeof bm);
    dk_playhead_draw(&bare, &v.window, 24000, 0);
    assert(bm[10][47] == 0);
    dk_playhead_style wide = dk_playhead_style_stock();
    wide.width = 3;
    memset(bm, 0, sizeof bm);
    dk_playhead_draw(&canvas, &v.window, 24000, &wide);
    assert(bm[0][46] == 0 && bm[0][47] == 1 && bm[0][48] == 1 && bm[0][49] == 1 && bm[0][50] == 0);
    /* two voices: the line of each */
    memset(bm, 0, sizeof bm);
    dk_playhead_draw(&canvas, &v.window, 0, 0);
    dk_playhead_draw(&canvas, &v.window, 48000, 0);
    assert(bm[5][0] == 1 && bm[5][94] == 1 && bm[5][47] == 0);
}

static void check_frame_window(void)
{
    dk_frame_window w = {1000, 800, 95};
    assert(dk_frame_window_contains(&w, 1000) && dk_frame_window_contains(&w, 1800));
    assert(!dk_frame_window_contains(&w, 999) && !dk_frame_window_contains(&w, 1801));
    /* the first frame is column 0, the last the last column; outside, the nearest edge */
    assert(dk_frame_window_column(&w, 1000) == 0 && dk_frame_window_column(&w, 1800) == 94);
    assert(dk_frame_window_column(&w, 0) == 0 && dk_frame_window_column(&w, 90000) == 94);
    assert(dk_frame_window_column(&w, 1400) == 47);
    /* a window with no span reads as one frame; with fewer than two columns everything is column 0 */
    dk_frame_window one = {5, 0, 95};
    assert(dk_frame_window_column(&one, 6) == 94 && dk_frame_window_column(&one, 5) == 0);
    dk_frame_window thin = {0, 100, 1};
    assert(dk_frame_window_column(&thin, 50) == 0);
    /* the first frame of a column, over the whole window */
    assert(dk_frame_window_frame(&w, 0) == 1000 && dk_frame_window_frame(&w, 95) == 1800);
    /* a sample of 4 G frames does not overflow */
    dk_frame_window huge = {0, 0xfffffff0u, 95};
    {
        int32_t mid = dk_frame_window_column(&huge, 0x7ffffff8u);
        assert(mid >= 46 && mid <= 47);
    }
}

static void check_status(void)
{
    unsigned char empty[H][W];
    dk_waveform_view v = view(0, 127, 0, 127, 0, 127);
    v.status = DK_WAVEFORM_EMPTY;
    draw(&v, 0);
    copy(empty);
    assert(bm[MID][50] == 1 && bm[MID - 1][50] == 0 && bm[MID + 1][50] == 0); /* the zero line */
    assert(bm[10][0] == 1 && text_calls == 0);                                /* START's line */
    /* loading never draws the peaks it was given: it is the empty picture */
    v = view(loud, 127, 0, 127, 0, 127);
    v.status = DK_WAVEFORM_LOADING;
    draw(&v, 0);
    assert(memcmp(empty, bm, sizeof bm) == 0);
    /* NO DETAIL: the text is in the middle of the plot on a clear box of its own, and the peaks stay outside it */
    v = view(loud, 48000, 19000, 6000, 20000, 24000);
    v.status = DK_WAVEFORM_NO_DETAIL;
    draw(&v, 0);
    assert(text_calls == 1 && !strcmp(text_s, "NO DETAIL"));
    int tw = 9 * 4;
    assert(text_x >= 0 && text_x + tw <= W && text_y >= 0 && text_y + 6 <= H &&
           text_x == (W - tw) / 2 && text_y == (H - 6) / 2);
    for (int y = text_y - 2; y < text_y + 8; y++)
        for (int x = text_x - 2; x < text_x + tw + 2; x++)
            assert(bm[y][x] == 0);
    assert(bm[MID - 12][10] == 1 || bm[MID - 12][60] == 1 ||
           bm[MID - 8][10] == 1); /* peaks outside the box */
    /* once a window answers the status is READY and the text goes */
    v.status = DK_WAVEFORM_READY;
    draw(&v, 0);
    assert(text_calls == 0);
    /* a canvas with no text call draws no text and no crash */
    dk_canvas bare = canvas;
    bare.text = 0;
    v.status = DK_WAVEFORM_NO_DETAIL;
    memset(bm, 0, sizeof bm);
    dk_waveform_draw(&bare, &v, 0);
    dk_waveform_draw(0, &v, 0);
    dk_waveform_draw(&canvas, 0, 0);
    dk_canvas tiny = canvas;
    tiny.width = 1;
    dk_waveform_draw(&tiny, &v, 0);
}

static void check_sources(void)
{
    /* a 128 frame sample at 4x spans fewer frames than pixels: every pixel repeats a source bin, no gaps */
    dk_sample_peak flat128[512];
    for (unsigned i = 0; i < 512; i++)
        flat128[i].min = -16000, flat128[i].max = 16000;
    dk_waveform_view v = view(flat128, 128, 0, 32, 0, 128);
    draw(&v, 0);
    for (int x = 8; x < 89; x++)
        assert(bm[MID - 4][x] == 1);
    /* the ramp: the view changes the picture */
    dk_sample_peak ramp[512];
    unsigned char before[H][W];
    for (unsigned i = 0; i < 512; i++)
        ramp[i].min = (int16_t)-(int)(i * 40), ramp[i].max = (int16_t)(i * 40);
    v = view(ramp, 51200, 0, 51200, 0, 25800);
    draw(&v, 0);
    copy(before);
    v.window.span = 40960;
    draw(&v, 0);
    assert(memcmp(before, bm, sizeof bm) != 0);
    /* exact columns are drawn as given; a column count other than the width falls back to the overview */
    dk_sample_peak cols[W];
    for (unsigned i = 0; i < W; i++) {
        cols[i].min = 0;
        cols[i].max = (i & 1) ? 0 : 30000;
    }
    v = view(flat, 51200, 0, 800, 0, 51200);
    v.exact = cols;
    v.exact_cols = W;
    draw(&v, 0);
    for (int x = 8; x < 89; x++)
        assert(bm[MID - 8][x] == !(x & 1));
    v.exact_cols = 50;
    draw(&v, 0);
    assert(bm[MID - 6][51] == 1 && bm[MID - 6][50] == 1);
    /* a held window over the view is the source where it covers; the overview (silent here) elsewhere */
    dk_sample_peak held[W], coarse[10];
    for (unsigned i = 0; i < W; i++)
        held[i].min = 0, held[i].max = 30000;
    v = view(zero, 51200, 0, 800, 0, 51200);
    v.held = held;
    v.held_first = 0;
    v.held_span = 800;
    v.held_cols = W;
    draw(&v, 0);
    for (int x = 8; x < 89; x++)
        assert(bm[MID - 4][x] == 1);
    v.held_first = 400;
    v.held_span = 400;
    draw(&v, 0);
    for (int x = 8; x < 45; x++)
        assert(bm[MID - 4][x] == 0);
    for (int x = 55; x < 89; x++)
        assert(bm[MID - 4][x] == 1);
    for (unsigned i = 0; i < 10; i++)
        coarse[i].min = 0, coarse[i].max = (i >= 1 && i <= 3) ? 30000 : 0;
    v = view(zero, 51200, 100, 200, 0, 51200);
    v.held = coarse;
    v.held_first = 0;
    v.held_span = 800;
    v.held_cols = 10;
    draw(&v, 0);
    for (int x = 8; x < 89; x++)
        assert(bm[MID - 4][x] == 1);
    /* an exact window wins over a held one */
    dk_sample_peak none[W];
    memset(none, 0, sizeof none);
    v = view(zero, 51200, 0, 800, 0, 51200);
    v.held = held;
    v.held_first = 0;
    v.held_span = 800;
    v.held_cols = W;
    v.exact = none;
    v.exact_cols = W;
    draw(&v, 0);
    for (int x = 8; x < 89; x++)
        assert(bm[MID - 4][x] == 0);
}

static void check_gain(void)
{
    dk_sample_peak cols[W];
    for (unsigned i = 0; i < W; i++)
        cols[i].min = -2000, cols[i].max = 2000;
    dk_waveform_view v = view(0, 51200, 0, 800, 0, 51200);
    v.exact = cols;
    v.exact_cols = W;
    /* gain limit 256 (off): 2000 is under a pixel of the 13 row radius, a flat line */
    dk_peaks_style flat = dk_peaks_style_stock();
    dk_waveform_style off = dk_waveform_style_stock();
    flat.gain_max_q8 = 256;
    off.peaks = &flat;
    draw(&v, &off);
    assert(bm[MID - 1][50] == 0 && bm[MID][50] == 1 && bm[MID + 1][50] == 0);
    /* stock: 8x at most, so 2000 is 16000, 6 rows each side */
    draw(&v, 0);
    assert(bm[MID - 6][50] == 1 && bm[MID - 7][50] == 0 && bm[MID + 6][50] == 1 &&
           bm[MID + 7][50] == 0);
    /* 16000 is lifted by about 2x to the full radius less 1 */
    for (unsigned i = 0; i < W; i++)
        cols[i].min = -16000, cols[i].max = 16000;
    draw(&v, 0);
    assert(bm[MID - 12][50] == 1 && bm[MID - 13][50] == 0 && bm[MID + 12][50] == 1 &&
           bm[MID + 13][50] == 0);
    /* silence stays the one line */
    for (unsigned i = 0; i < W; i++)
        cols[i].min = cols[i].max = 0;
    draw(&v, 0);
    assert(bm[MID][50] == 1 && bm[MID - 1][50] == 0 && bm[MID + 1][50] == 0);
}

static void check_part_styles(void)
{
    uint32_t at = 24000;
    dk_waveform_view v = view(zero, 48000, 0, 48000, 0, 48000);
    dk_playhead_style wide = dk_playhead_style_stock();
    dk_waveform_style style = dk_waveform_style_stock();
    v.status = DK_WAVEFORM_EMPTY;
    v.playhead = &at;
    /* the stock style holds no part style: every part is stock */
    assert(!style.peaks && !style.markers && !style.playhead);
    draw(&v, &style);
    assert(bm[3][47] == 1 && bm[3][46] == 0 && bm[3][48] == 0);
    /* one part style set and the others NULL: that part changes, the others stay stock */
    wide.width = 3;
    style.playhead = &wide;
    draw(&v, &style);
    assert(bm[3][46] == 0 && bm[3][47] == 1 && bm[3][48] == 1 && bm[3][49] == 1 && bm[3][50] == 0);
    assert(bm[MID][10] == 1); /* the zero line of the stock peaks */
}

int main(void)
{
    init_peaks();
    check_arrows();
    check_marks_over_loud_audio();
    check_loop_start();
    check_hatches();
    check_older_views();
    check_frame_window();
    check_playhead();
    check_status();
    check_sources();
    check_gain();
    check_part_styles();
    return 0;
}
