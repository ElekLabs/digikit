/* Checks the layout layer (<dk/ui/layout/split.h>, inset.h, align.h, knob_grid.h, list_area.h, strips.h): the arithmetic of the boxes (sizes, gaps, rounding, empty, negative and oversized
   inputs, boxes partly outside the parent) and that drawing through a box lights exactly the box's pixels, over a 40 x 30 buffer whose fill calls clip as the providers do. */
#include <assert.h>
#include <stdlib.h>
#include <string.h>
#include <dk/ui/components/param_row.h>
#include <dk/ui/layout/align.h>
#include <dk/ui/layout/browser_window.h>
#include <dk/ui/layout/inset.h>
#include <dk/ui/layout/grid.h>
#include <dk/ui/layout/knob_grid.h>
#include <dk/ui/layout/list_area.h>
#include <dk/ui/layout/list_rows.h>
#include <dk/ui/layout/split.h>
#include <dk/ui/layout/strips.h>

enum { W = 40, H = 30 };
static unsigned char px[H][W];

static void fill(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d, int32_t color)
{
    (void)self;
    for (int y = b; y <= d; y++)
        for (int x = a; x <= c; x++)
            if (x >= 0 && y >= 0 && x < W && y < H)
                px[y][x] = (unsigned char)(color ? 1 : 0);
}
static dk_canvas root;
static void init_root(void)
{
    memset(&root, 0, sizeof root);
    root.width = W;
    root.height = H;
    root.fill_rect = fill;
    memset(px, 0, sizeof px);
}
/* a box as the bounds the arithmetic gave: x, y, w, h */
static void is(const dk_sub_canvas *b, int x, int y, int w, int h)
{
    assert(b->x == x && b->y == y);
    assert((int)b->canvas.width == w && (int)b->canvas.height == h);
}
static void sentinel(dk_sub_canvas *out, int n)
{
    for (int i = 0; i < n; i++)
        out[i] = dk_canvas_sub(&root, 99, 99, 99, 99);
}
static void untouched(const dk_sub_canvas *b)
{
    is(b, 99, 99, 99, 99);
}
/* the pixels lit on the buffer equal the rectangle x..x+w-1, y..y+h-1 of the root, inside the root */
static void lit_is(int x, int y, int w, int h)
{
    for (int j = 0; j < H; j++)
        for (int i = 0; i < W; i++)
            assert(px[j][i] == (i >= x && i < x + w && j >= y && j < y + h));
}

static void equal_split(void)
{
    dk_sub_canvas o[8];
    init_root();
    /* 30 high, 3 rows, gap 0: 10 each */
    dk_layout_rows(&root, 3, 0, o);
    is(&o[0], 0, 0, 40, 10);
    is(&o[1], 0, 10, 40, 10);
    is(&o[2], 0, 20, 40, 10);
    /* 40 wide, 3 columns, gap 2: 36 left, 12 each */
    dk_layout_cols(&root, 3, 2, o);
    is(&o[0], 0, 0, 12, 30);
    is(&o[1], 14, 0, 12, 30);
    is(&o[2], 28, 0, 12, 30);
    /* 40 wide, 3 columns, gap 0: 13 13 13 and 1 left, to the first */
    dk_layout_cols(&root, 3, 0, o);
    is(&o[0], 0, 0, 14, 30);
    is(&o[1], 14, 0, 13, 30);
    is(&o[2], 27, 0, 13, 30);
    /* 5 rows of 30 with gap 1: 26 left, 5 each and 1 over: 6 5 5 5 5, filling the box exactly */
    dk_layout_rows(&root, 5, 1, o);
    is(&o[0], 0, 0, 40, 6);
    is(&o[4], 0, 25, 40, 5);
    assert(o[4].y + (int)o[4].canvas.height == H);
    /* one part is the whole box; a negative gap counts as 0 */
    dk_layout_rows(&root, 1, 5, o);
    is(&o[0], 0, 0, 40, 30);
    dk_layout_cols(&root, 2, -9, o);
    is(&o[0], 0, 0, 20, 30);
    is(&o[1], 20, 0, 20, 30);
}

static void empty_and_oversized(void)
{
    dk_sub_canvas o[8];
    init_root();
    /* n = 0, NULL box, NULL out write nothing */
    sentinel(o, 2);
    dk_layout_rows(&root, 0, 1, o);
    dk_layout_cols(NULL, 2, 1, o);
    dk_layout_rows(&root, 2, 1, NULL);
    untouched(&o[0]);
    untouched(&o[1]);
    /* more parts than pixels: the first 3 get one pixel, the rest none, never past the end */
    dk_layout_cols(&root, 8, 0, o);
    dk_canvas bar = root;
    bar.width = 3;
    dk_layout_cols(&bar, 8, 0, o);
    is(&o[0], 0, 0, 1, 30);
    is(&o[2], 2, 0, 1, 30);
    is(&o[3], 3, 0, 0, 30);
    is(&o[7], 3, 0, 0, 30);
    /* gaps larger than the box: parts of no pixels, parked at the end */
    dk_layout_rows(&root, 4, 20, o);
    is(&o[0], 0, 0, 40, 0);
    is(&o[1], 0, 20, 40, 0);
    is(&o[2], 0, 30, 40, 0);
    is(&o[3], 0, 30, 40, 0);
    /* a box with no pixels */
    bar.height = 0;
    dk_layout_rows(&bar, 2, 1, o);
    is(&o[0], 0, 0, 3, 0);
    is(&o[1], 0, 0, 3, 0);
    /* an absurd gap and count stay in range */
    dk_layout_rows(&root, 3, 0x7fffffff, o);
    is(&o[0], 0, 0, 40, 0);
}

static void sized_split(void)
{
    dk_sub_canvas o[8];
    int32_t a[3] = {7, 0, 7}, b[4] = {0, 5, 0, 0}, c[2] = {100, 0}, d[3] = {-4, 6, 0};
    init_root();
    /* title, body, hint: the body takes the rest */
    dk_layout_rows_sized(&root, 3, 0, a, o);
    is(&o[0], 0, 0, 40, 7);
    is(&o[1], 0, 7, 40, 16);
    is(&o[2], 0, 23, 40, 7);
    /* gaps come off before the flexible share: 40 - 3 - 5 = 32 over 3 flexible, 11 11 10 */
    dk_layout_cols_sized(&root, 4, 1, b, o);
    is(&o[0], 0, 0, 11, 30);
    is(&o[1], 12, 0, 5, 30);
    is(&o[2], 18, 0, 11, 30);
    is(&o[3], 30, 0, 10, 30);
    /* an oversized fixed part is cut to what remains; the flexible one gets nothing */
    dk_layout_cols_sized(&root, 2, 0, c, o);
    is(&o[0], 0, 0, 40, 30);
    is(&o[1], 40, 0, 0, 30);
    /* a negative size is flexible; NULL sizes are all flexible */
    dk_layout_rows_sized(&root, 3, 0, d, o);
    is(&o[0], 0, 0, 40, 12);
    is(&o[1], 0, 12, 40, 6);
    is(&o[2], 0, 18, 40, 12);
    dk_layout_rows_sized(&root, 2, 0, NULL, o);
    is(&o[0], 0, 0, 40, 15);
    is(&o[1], 0, 15, 40, 15);
}

static void inset_and_place(void)
{
    dk_sub_canvas b, p;
    init_root();
    b = dk_layout_inset(&root, 1, 2, 3, 4);
    is(&b, 1, 2, 36, 24);
    b = dk_layout_inset(&root, 0, 0, 0, 0);
    is(&b, 0, 0, 40, 30);
    b = dk_layout_inset(&root, 30, 40, 30,
                        40); /* more than the box: empty, at the left and top margin */
    is(&b, 30, 40, 0, 0);
    b = dk_layout_inset(&root, -2, -3, -1, 0); /* a negative margin grows the box */
    is(&b, -2, -3, 43, 33);
    /* an inset of an inset is relative to the first */
    b = dk_layout_inset(&root, 5, 5, 5, 5);
    p = dk_layout_inset(&b.canvas, 1, 1, 1, 1);
    is(&p, 1, 1, 28, 18);
    p = dk_layout_place(&root, 10, 6, DK_ALIGN_LEFT, DK_ALIGN_TOP);
    is(&p, 0, 0, 10, 6);
    p = dk_layout_place(&root, 10, 6, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    is(&p, 15, 12, 10, 6);
    p = dk_layout_place(&root, 10, 6, DK_ALIGN_RIGHT, DK_ALIGN_BOTTOM);
    is(&p, 30, 24, 10, 6);
    /* odd space rounds the centre down */
    p = dk_layout_place(&root, 9, 5, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    is(&p, 15, 12, 9, 5);
    /* a child larger than the box hangs out, centred with the extra pixel on the left; a negative size is 0 */
    p = dk_layout_place(&root, 45, 31, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    is(&p, -3, -1, 45, 31);
    p = dk_layout_place(&root, -5, -5, DK_ALIGN_RIGHT, DK_ALIGN_BOTTOM);
    is(&p, 40, 30, 0, 0);
}

/* the one grid rule over a shape that is not the knob page's: 13 x 13 cells at a pitch of 15 across and 16 down, 8 columns (the track toggle grid) */
static void grid_cells(void)
{
    const dk_grid g = {8, 13, 13, 15, 16}, line = {0, 13, 13, 15, 16};
    dk_sub_canvas c[17];
    init_root();
    dk_layout_grid(&root, &g, 17, c);
    is(&c[0], 0, 0, 13, 13);
    is(&c[7], 7 * 15, 0, 13, 13);
    is(&c[8], 0, 16, 13, 13);
    is(&c[10], 2 * 15, 16, 13, 13);
    is(&c[16], 0, 2 * 16, 13, 13);
    dk_layout_grid(&root, &line, 9, c);
    is(&c[8], 8 * 15, 0, 13, 13); /* no columns: one row */
    c[0] = dk_layout_grid_cell(&root, &g, 9);
    is(&c[0], 15, 16, 13, 13);
    sentinel(c, 1);
    dk_layout_grid(&root, &g, 0, c);
    untouched(&c[0]);
    dk_layout_grid(NULL, &g, 3, c);
    dk_layout_grid(&root, NULL, 3, c);
    untouched(&c[0]);
}

static void stock_layouts(void)
{
    dk_sub_canvas c[8], list, bar, title, body, hint;
    init_root();
    const dk_grid row = dk_knob_grid(0), page = dk_knob_grid(4);
    dk_layout_grid(&root, &row, 3, c);
    is(&c[0], 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H);
    is(&c[1], DK_PARAM_CELL_PITCH, 0, 25, DK_PARAM_ROW_H);
    is(&c[2], 2 * DK_PARAM_CELL_PITCH, 0, 25,
       DK_PARAM_ROW_H); /* partly outside the box: kept, cut when drawn */
    dk_layout_grid(&root, &page, 6, c);
    is(&c[3], 3 * DK_PARAM_CELL_PITCH, 0, 25, DK_PARAM_ROW_H);
    is(&c[4], 0, DK_PARAM_ROW_PITCH, 25, DK_PARAM_ROW_H);
    is(&c[5], DK_PARAM_CELL_PITCH, DK_PARAM_ROW_PITCH, 25, DK_PARAM_ROW_H);
    sentinel(c, 1);
    dk_layout_grid(&root, &page, 0, c);
    untouched(&c[0]);
    /* cells far past the box are clamped like dk_sub_coord, not wrapped */
    {
        enum { N = 45000 };
        dk_sub_canvas *big = malloc(N * sizeof *big);
        assert(big);
        const dk_grid column = {1, 25, 25, 26, 27}, wide = {N, 25, 25, 26, 27};
        dk_layout_grid(&root, &column, N, big);
        assert(big[N - 1].y == DK_SUB_COORD_LIMIT && big[N - 1].x == 0);
        dk_layout_grid(&root, &wide, N, big);
        assert(big[N - 1].x == DK_SUB_COORD_LIMIT && big[N - 1].y == 0);
        free(big);
    }
    dk_layout_list_area(&root, &list, &bar);
    is(&list, 0, 0, 34, 30);
    is(&bar, 35, 0, 5, 30);
    assert(list.x + (int)list.canvas.width + DK_LIST_SCROLL_GAP == bar.x);
    dk_canvas narrow = root;
    narrow.width = 4;
    dk_layout_list_area(&narrow, &list, &bar);
    is(&list, 0, 0, 0, 30);
    is(&bar, 0, 0, 4, 30);
    dk_layout_list_area(&root, NULL, &bar);
    /* the rows of a list: a pitch apart from the top, as wide as the box; as many as fit */
    assert(dk_layout_list_visible(&root, 11) == 2 && dk_layout_list_visible(&root, 8) == 3);
    assert(dk_layout_list_visible(&root, 0) == 0);
    dk_layout_list_rows(&root, 8, 3, c);
    is(&c[0], 0, 0, 40, 8);
    is(&c[2], 0, 16, 40, 8);
    /* the places of a child in a box: corners, edges, the centre */
    {
        dk_sub_canvas p = dk_layout_place_at(&root, 10, 6, DK_PLACE_TOP_RIGHT);
        is(&p, 30, 0, 10, 6);
        p = dk_layout_place_at(&root, 10, 6, DK_PLACE_BOTTOM);
        is(&p, 15, 24, 10, 6);
        p = dk_layout_place_at(&root, 10, 6, DK_PLACE_LEFT);
        is(&p, 0, 12, 10, 6);
        p = dk_layout_place_at(&root, 10, 6, DK_PLACE_CENTER);
        is(&p, 15, 12, 10, 6);
    }
    dk_layout_strips(&root, &title, &body, &hint);
    is(&title, 0, 0, 40, DK_STRIP_TITLE_H);
    is(&body, 0, DK_STRIP_TITLE_H, 40, 30 - DK_STRIP_TITLE_H - DK_STRIP_HINT_H);
    is(&hint, 0, 30 - DK_STRIP_HINT_H, 40, DK_STRIP_HINT_H);
    dk_canvas low = root;
    low.height = 10;
    dk_layout_strips(&low, &title, &body, &hint);
    is(&title, 0, 0, 40, 8);
    is(&body, 0, 8, 40, 0);
    is(&hint, 0, 8, 40, 2);
}

static void drawing_clips(void)
{
    dk_sub_canvas o[3], inner;
    /* a fill far larger than the box lights the box only, and the gaps stay dark */
    init_root();
    dk_layout_cols(&root, 2, 4, o);
    o[1].canvas.fill_rect(&o[1].canvas, -50, -50, 50, 50, 1);
    lit_is(22, 0, 18, 30);
    init_root();
    dk_layout_rows_sized(&root, 3, 2, (const int32_t[3]){5, 0, 5}, o);
    o[1].canvas.fill_rect(&o[1].canvas, -9, -9, 99, 99, 1);
    lit_is(0, 7, 40, 16);
    /* a box nested through inset and place stays inside the outer one */
    init_root();
    inner = dk_layout_inset(&o[1].canvas, 3, 3, 3, 3);
    dk_sub_canvas dot = dk_layout_place(&inner.canvas, 4, 4, DK_ALIGN_RIGHT, DK_ALIGN_BOTTOM);
    dot.canvas.fill_rect(&dot.canvas, -20, -20, 20, 20, 1);
    lit_is(33, 16, 4, 4);
    /* a knob cell partly off the box is cut by the box */
    init_root();
    const dk_grid row = dk_knob_grid(0);
    dk_layout_grid(&root, &row, 3, o);
    o[1].canvas.fill_rect(&o[1].canvas, 0, 0, 24, 24, 1);
    o[2].canvas.fill_rect(&o[2].canvas, 0, 0, 24, 24, 1);
    for (int j = 0; j < H; j++)
        for (int i = 0; i < W; i++)
            assert(px[j][i] == (i >= 26 && j < 25));
}

/* a counted box counts the lit pixels it and the boxes made inside it cut off; a clearing fill cuts nothing that was lit */
static void counting(void)
{
    dk_clip_count cut = {0, 0};
    dk_sub_canvas outer, inner;
    init_root();
    outer = dk_canvas_sub_counted(&root, 0, 0, 10, 10, &cut);
    outer.canvas.fill_rect(&outer.canvas, 0, 0, 9, 9, 1);
    assert(cut.pixels == 0);
    outer.canvas.fill_rect(&outer.canvas, 8, 8, 11, 11, 1); /* 4 x 4, of which 2 x 2 are inside */
    assert(cut.pixels == 12);
    outer.canvas.fill_rect(&outer.canvas, 20, 20, 25, 25, 0); /* clearing: not counted */
    assert(cut.pixels == 12);
    inner = dk_canvas_sub(&outer.canvas, 5, 5, 3, 3); /* inherits the record */
    inner.canvas.fill_rect(&inner.canvas, 0, 0, 3, 3,
                           1); /* one row and one column too many: 7 pixels */
    assert(cut.pixels == 19);
    inner = dk_canvas_sub(&root, 0, 0, 3, 3); /* a box of an uncounted parent does not count */
    inner.canvas.fill_rect(&inner.canvas, 0, 0, 9, 9, 1);
    assert(cut.pixels == 19 && cut.chars == 0);
}

/* the browser window: the block never moves, so a side with no item is blank, and the stock box holds 2 rows above the block (the third is under the title) and 4 below */
static void browser_window(void)
{
    dk_browser_window w;
    assert(dk_layout_browser_above_fit(6, 6, 6) == 2 &&
           dk_layout_browser_below_fit(35, 6, 56) == 4);
    assert(dk_layout_browser_above_fit(6, 0, 6) == 0 &&
           dk_layout_browser_below_fit(35, 0, 56) == 0);
    w = dk_layout_browser_window(12, 4, 2, 4);
    assert(w.cursor == 4 && w.above == 2 && w.below == 4);
    w = dk_layout_browser_window(12, 0, 2, 4);
    assert(w.cursor == 0 && w.above == 0 && w.below == 4);
    w = dk_layout_browser_window(12, 11, 2, 4);
    assert(w.cursor == 11 && w.above == 2 && w.below == 0);
    w = dk_layout_browser_window(12, 99, 2, 4);
    assert(w.cursor == 11 && w.below == 0);
    w = dk_layout_browser_window(1, 0, 2, 4);
    assert(w.cursor == 0 && w.above == 0 && w.below == 0);
    w = dk_layout_browser_window(0, 3, 2, 4);
    assert(w.above == 0 && w.below == 0);
    w = dk_layout_browser_window(3, 1, 2, 4);
    assert(w.above == 1 && w.below == 1);
}

/* A box over no parent is empty and harmless; a call with no `out` writes nothing. */
static void refused_boxes(void)
{
    dk_sub_canvas box = dk_canvas_sub(0, 2, 3, 10, 10), counted;
    dk_clip_count cut = {0, 0};
    assert(box.canvas.width == 0 && box.canvas.height == 0);
    box.canvas.fill_rect(&box.canvas, 0, 0, 5, 5, 1);
    box.canvas.text(&box.canvas, 0, 0, "ABC");
    assert(box.canvas.text_width(&box.canvas, "ABC") == 0);
    counted = dk_canvas_sub_counted(0, 0, 0, 4, 4, &cut);
    assert(counted.canvas.width == 0 && counted.canvas.height == 0);
    dk_canvas_sub_into(0, 0, 0, 0, 4, 4);
    dk_canvas_sub_counted_into(0, 0, 0, 0, 4, 4, 0);
}

int main(void)
{
    refused_boxes();
    browser_window();
    counting();
    equal_split();
    empty_and_oversized();
    sized_split();
    inset_and_place();
    grid_cells();
    stock_layouts();
    drawing_clips();
    return 0;
}
