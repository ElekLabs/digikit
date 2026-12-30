/* Checks the decisions of the row columns (<dk/ui/layout/row_columns.h>) and the column row (<dk/ui/components/column_row.h>) over a fake canvas that measures 5 pixels a character:
   the widest text of a column, the boxes of fixed and flex columns (the flex one takes the rest and is the one cut, to 0; the fixed ones stay whole), the gaps, the margins of a row
   with a glyph, a right-aligned text ending at its box's right edge, a flex text cut by whole characters and a scrolled one starting at the state's offset. */
#include <assert.h>
#include <string.h>
#include <dk/ui/components/column_row.h>

enum { CHAR_W = 5, WIDTH = 100 };
static char texts[4][40];
static int32_t xs[4];
static unsigned text_calls;

/* the block clock the components read: no time passes in this test; the scroll is wound */
uint32_t dk_time_blocks(void)
{
    return 0;
}

static void text(const dk_canvas *self, int32_t x, int32_t y, const char *s)
{
    (void)self;
    (void)y;
    assert(text_calls < 4);
    xs[text_calls] = x;
    strcpy(texts[text_calls++], s);
}
static void fill(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d, int32_t color)
{
    (void)self;
    (void)a;
    (void)b;
    (void)c;
    (void)d;
    (void)color;
}
static void invert(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d)
{
    (void)self;
    (void)a;
    (void)b;
    (void)c;
    (void)d;
}
static int32_t text_width(const dk_canvas *self, const char *s)
{
    (void)self;
    return (int32_t)strlen(s) * CHAR_W;
}
static int32_t text_width_in(const dk_canvas *self, dk_font f, const char *s)
{
    (void)f;
    return text_width(self, s);
}
static void text_in(const dk_canvas *self, int32_t x, int32_t y, dk_font f, const char *s)
{
    (void)f;
    text(self, x, y, s);
}
static int32_t text_height_in(const dk_canvas *self, dk_font f)
{
    (void)self;
    (void)f;
    return 6;
}

static void init(dk_canvas *c, uint32_t width)
{
    memset(c, 0, sizeof *c);
    c->width = width;
    c->height = 8;
    c->text = text;
    c->fill_rect = fill;
    c->invert_rect = invert;
    c->text_width = text_width;
    c->text_in = text_in;
    c->text_width_in = text_width_in;
    c->text_height_in = text_height_in;
}

int main(void)
{
    static const char *const tags[] = {"SYN", "FX", "TOOL", 0};
    const dk_column_spec spec[3] = {
        {DK_COLUMN_FIXED, 10, 3}, {DK_COLUMN_FLEX, 0, 4}, {DK_COLUMN_FIXED, 20, 99}};
    dk_canvas root;
    dk_sub_canvas col[3];
    init(&root, WIDTH);

    /* a fit column is the widest text; no texts or no measuring is 0 */
    assert(dk_layout_widest_text(&root, tags, 3) == 4 * CHAR_W);
    assert(dk_layout_widest_text(&root, tags, 0) == 0);
    assert(dk_layout_widest_text(0, tags, 3) == 0);

    /* fixed columns keep their width, the flex one takes the rest after the gaps (none after the last) */
    dk_layout_row_columns(&root, 3, spec, col);
    assert(col[0].canvas.width == 10 && col[0].x == 0);
    assert(col[1].canvas.width == WIDTH - 10 - 3 - 4 - 20 && col[1].x == 13);
    assert(col[2].canvas.width == 20 && col[2].x == WIDTH - 20);
    assert(col[0].canvas.height == 8);

    /* the flex column is cut, to 0, and the fixed columns stay whole when the row is narrower than they are */
    init(&root, 30);
    dk_layout_row_columns(&root, 3, spec, col);
    assert(col[0].canvas.width == 10 && col[1].canvas.width == 0 && col[2].canvas.width == 20);

    /* no flex column: the widths stay; a second flex column gets 0; no columns and an empty row are boxes with no pixels */
    {
        const dk_column_spec none[2] = {{DK_COLUMN_FIXED, 10, 0}, {DK_COLUMN_FIXED, -5, 0}};
        const dk_column_spec two[2] = {{DK_COLUMN_FLEX, 0, 0}, {DK_COLUMN_FLEX, 0, 0}};
        init(&root, WIDTH);
        dk_layout_row_columns(&root, 2, none, col);
        assert(col[0].canvas.width == 10 && col[1].canvas.width == 0);
        dk_layout_row_columns(&root, 2, two, col);
        assert(col[0].canvas.width == WIDTH && col[1].canvas.width == 0);
        dk_layout_row_columns(0, 2, two, col);
        assert(col[0].canvas.width == 0 && col[1].canvas.width == 0);
    }

    /* a row of a name and a tag: the margins are the style's, the tag ends at the right margin, the gap is clear */
    {
        const dk_column_spec nt[2] = {{DK_COLUMN_FLEX, 0, 6}, {DK_COLUMN_FIXED, 4 * CHAR_W, 0}};
        const dk_column_cell cell[2] = {{"A VERY LONG MODULE NAME HERE", DK_ALIGN_LEFT},
                                        {"FX", DK_ALIGN_RIGHT}};
        dk_column_row_view view = {0, 2, nt, cell};
        dk_scroll_text s = dk_scroll_text_make();
        dk_sub_canvas room = dk_column_row_room(&root, &view, 0);
        dk_layout_row_columns(&room.canvas, 2, nt, col);
        assert(col[0].canvas.width == WIDTH - DK_LIST_COMPACT_TEXT_X * 2 - 4 * CHAR_W - 6);
        assert(col[1].canvas.width == 4 * CHAR_W);
        view.glyph = (const dk_glyph *)&s; /* only its presence moves the margin */
        room = dk_column_row_room(&root, &view, 0);
        dk_layout_row_columns(&room.canvas, 2, nt, col);
        assert(col[0].canvas.width ==
               WIDTH - DK_SELECTION_TEXT_X_ICON - DK_LIST_COMPACT_TEXT_X - 4 * CHAR_W - 6);
        view.glyph = 0;
        room = dk_column_row_room(&root, &view, 0);
        dk_layout_row_columns(&room.canvas, 2, nt, col);

        /* the name is cut by whole characters to its box; the tag is whole, right-aligned, and a gap clear of the name */
        dk_column_row_draw(&root, &view, 0, 0, 0);
        assert(text_calls == 2);
        assert((int32_t)strlen(texts[0]) * CHAR_W <= (int32_t)col[0].canvas.width);
        assert((int32_t)(strlen(texts[0]) + 1) * CHAR_W > (int32_t)col[0].canvas.width);
        assert(!strcmp(texts[1], "FX"));
        assert(xs[1] == WIDTH - DK_LIST_COMPACT_TEXT_X - 2 * CHAR_W);
        assert(xs[1] - (xs[0] + (int32_t)strlen(texts[0]) * CHAR_W) >= 6);

        /* a scrolled name starts at the state's offset; a missing text leaves its column empty; no canvas draws nothing */
        dk_scroll_text_wind(&s, (1 + DK_SCROLL_TEXT_PAUSE_STEPS + 2) * DK_SCROLL_TEXT_STEP_MS);
        dk_column_row_advance(&root, &view, &s, 0);
        assert(s.offset == 2);
        text_calls = 0;
        dk_column_row_draw(&root, &view, &s, 1, 0);
        assert(text_calls == 2 && texts[0][0] == 'V');
        text_calls = 0;
        {
            const dk_column_cell empty[2] = {{"ABC", DK_ALIGN_LEFT}, {0, DK_ALIGN_RIGHT}};
            const dk_column_row_view v2 = {0, 2, nt, empty};
            dk_column_row_draw(&root, &v2, 0, 0, 0);
            assert(text_calls == 1 && !strcmp(texts[0], "ABC"));
        }
        dk_column_row_draw(0, &view, 0, 0, 0);
        assert(text_calls == 1);
    }
    return 0;
}
