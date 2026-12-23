/* Checks the parameter row (<dk/ui/components/param_row.h>) with exact pixels: where each cell puts its knob, label and value, what the
   selection inverts, and that the range given on a draw picks the knob frame. The canvas is a 99 x 53 pixel buffer whose calls clip as the
   providers do; its text is a fake font (a filled box of 6 x 6 per character, advance 6). */
#include <assert.h>
#include <string.h>
#include <signal.h>
#include <sys/wait.h>
#include <unistd.h>
#include <dk/ui/components/param_page.h>
#include <dk/ui/components/param_row.h>
#include "../../../runtime/apps/ui-components/src/ui_components.h"
#include <dk/ui/widgets/encoder.h>

enum { W = 99, H = 53 };
static unsigned char px[H][W], want[H][W];

static void set(unsigned char (*b)[W], int x, int y, int v)
{
    if (x >= 0 && y >= 0 && x < W && y < H)
        b[y][x] = (unsigned char)v;
}
static void rect(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d, int32_t color)
{
    (void)self;
    for (int y = b; y <= d; y++)
        for (int x = a; x <= c; x++)
            set(px, x, y, color ? 1 : 0);
}
static void invert(const dk_canvas *self, int32_t a, int32_t b, int32_t c, int32_t d)
{
    (void)self;
    for (int y = b; y <= d; y++)
        for (int x = a; x <= c; x++)
            if (x >= 0 && y >= 0 && x < W && y < H)
                px[y][x] ^= 1;
}
static void text(const dk_canvas *self, int32_t x, int32_t y, const char *s)
{
    (void)self;
    for (int i = 0; s[i]; i++)
        for (int dy = 0; dy < 6; dy++)
            for (int dx = 0; dx < 6; dx++)
                set(px, x + 6 * i + dx, y + dy, 1);
    /* a 'g' has a descender: one more row under the box, as the stock font's g p q y j do */
    for (int i = 0; s[i]; i++)
        if (s[i] == 'g')
            for (int dx = 0; dx < 6; dx++)
                set(px, x + 6 * i + dx, y + 6, 1);
}
static int32_t text_width(const dk_canvas *self, const char *s)
{
    (void)self;
    return s ? (int32_t)strlen(s) * 6 : 0;
}
static void glyph(const dk_canvas *self, const dk_glyph *g, uint32_t frame, int32_t x, int32_t y)
{
    (void)self;
    if (frame >= g->frame_count)
        frame = g->frame_count - 1u;
    for (unsigned c = 0; c < g->w; c++)
        for (unsigned r = 0; r < g->h; r++)
            if (g->frames[frame * g->w + c] >> (31 - r) & 1)
                set(px, x + (int)c, y + (int)r, 1);
}
/* a box draws text through its parent's `text_in` and measures with `text_width_in` and `text_height_in` */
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
/* a box draws a glyph through its parent's `blit` */
static void blit(const dk_canvas *self, const uint32_t *columns, uint32_t w, uint32_t h, int32_t x,
                 int32_t y)
{
    (void)self;
    for (unsigned c = 0; c < w; c++)
        for (unsigned r = 0; r < h; r++)
            if (columns[c] >> (31 - r) & 1)
                set(px, x + (int)c, y + (int)r, 1);
}
static void clear(void)
{
    memset(px, 0, sizeof px);
    memset(want, 0, sizeof want);
}
static void same(void)
{
    assert(memcmp(px, want, sizeof px) == 0);
}
static void box(int x0, int y0, int x1, int y1)
{
    for (int y = y0; y <= y1; y++)
        for (int x = x0; x <= x1; x++)
            set(want, x, y, 1);
}

/* A 3 x 3 value glyph of two frames: frame 0 lights the top-left pixel, frame 1 the bottom-right one. */
static const uint32_t frames[6] = {0x80000000u, 0, 0, 0, 0, 0x20000000u};
static const dk_glyph g3 = {.w = 3,
                            .h = 3,
                            .kind = DK_GLYPH_KIND_VALUE,
                            .range = DK_GLYPH_RANGE_UNIPOLAR,
                            .frame_count = 2,
                            .frames = frames};
/* frame 1 column 2 holds bit 29: row 2. frames[3..5] is frame 1: column 2 is frames[5]. */

static uint32_t picture_w;
static const void *picture_arg;
static void picture(const dk_canvas *box, const void *arg)
{
    picture_w = box->width;
    picture_arg = arg;
}

static dk_sub_canvas the_box;
/* the box (x, y, w, h) of `parent`, valid until the next call */
static const dk_canvas *at(const dk_canvas *parent, int32_t x, int32_t y, int32_t w, int32_t h)
{
    the_box = dk_canvas_sub(parent, x, y, w, h);
    return &the_box.canvas;
}

int main(void)
{
    dk_canvas c = {.width = W,
                   .height = H,
                   .text = text,
                   .fill_rect = rect,
                   .invert_rect = invert,
                   .text_width = text_width,
                   .glyph = glyph,
                   .blit = blit,
                   .text_in = text_in,
                   .text_width_in = text_width_in,
                   .text_height_in = text_height_in};
    dk_param_cell cell = dk_param_cell_make("AB", &g3, 0, 0, 127);

    /* Unselected, value at the minimum: frame 0, 3 x 3 centred in the 25 x 17 box: x (25 - 3) / 2 = 11, y (17 - 3) / 2 = 7. Label of 12 wide at
       x (25 - 12) / 2 = 6 from the cell, y 19. A cell at (2, 1) shifts both. */
    clear();
    dk_param_cell_draw(at(&c, 2, 1, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    set(want, 2 + 11, 1 + 7, 1);
    box(2 + 6, 1 + 19, 2 + 6 + 11, 1 + 19 + 5);
    same();

    /* The value at the maximum picks frame 1 (bottom-right pixel). */
    clear();
    cell.value = 127;
    dk_param_cell_draw(at(&c, 2, 1, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    set(want, 2 + 11 + 2, 1 + 7 + 2, 1);
    box(2 + 6, 1 + 19, 2 + 6 + 11, 1 + 19 + 5);
    same();

    /* The range of this draw decides: 5 in 0..10 is the middle (frame 1 by rounding), 5 in 0..127 is the first frame. */
    clear();
    cell.value = 6;
    cell.max = 10;
    dk_param_cell_draw(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    assert(px[7 + 2][11 + 2] == 1 && px[7][11] == 0);
    clear();
    cell.max = 127;
    dk_param_cell_draw(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    assert(px[7][11] == 1 && px[7 + 2][11 + 2] == 0);

    /* Selected: the value text replaces the label and the whole 25 x 26 cell is inverted. */
    clear();
    cell.value = 0;
    cell.selected = 1;
    cell.value_text = "123";
    dk_param_cell_draw(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    set(want, 11, 7, 1);
    box(3, 19, 3 + 17, 19 + 5); /* 3 characters: 18 wide at (25 - 18) / 2 = 3 */
    for (int y = 0; y < DK_PARAM_ROW_H; y++)
        for (int x = 0; x < 25; x++)
            want[y][x] ^= 1;
    same();

    /* The highlight reaches the descender row of the value text (finding 203 section 7): "gravity" is cut to "grav", whose g
       lights the row under the text box; that row lies inside the cell and inverts with it, and nothing is lit outside. */
    clear();
    cell.value_text = "gravity";
    dk_param_cell_draw(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    for (int x = 0; x < W; x++) {
        /* the descender row is inside the highlight: lit where the g is not (its 6 columns, from x 0), inverted away where it is */
        assert(px[DK_PARAM_TEXT_Y + 6][x] == (x >= 6 && x < DK_PARAM_CELL_W));
        assert(px[DK_PARAM_ROW_H][x] == 0); /* the row under the highlight is clear */
    }
    for (int x = DK_PARAM_CELL_W; x < W; x++)
        for (int y = 0; y < H; y++)
            assert(px[y][x] == 0);

    /* Selected without a value text keeps the label. */
    clear();
    cell.value_text = 0;
    dk_param_cell_draw(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    set(want, 11, 7, 1);
    box(6, 19, 17, 24);
    for (int y = 0; y < DK_PARAM_ROW_H; y++)
        for (int x = 0; x < 25; x++)
            want[y][x] ^= 1;
    same();

    /* A row: the cells sit 26 pixels apart, each with its own label and selection. */
    {
        dk_param_cell row[3] = {cell, cell, cell};
        row[0].selected = 0;
        row[1].selected = 1;
        row[2].selected = 0;
        row[1].label = "A";
        row[2].label = 0;
        clear();
        dk_param_row_draw(at(&c, 3, 2, W - 3, DK_PARAM_ROW_H), row, 3, 0, 0);
        set(want, 3 + 11, 2 + 7, 1);
        box(3 + 6, 2 + 19, 3 + 17, 2 + 24);
        set(want, 3 + 26 + 11, 2 + 7, 1);
        box(3 + 26 + 9, 2 + 19, 3 + 26 + 14,
            2 + 24); /* one character: 6 wide at (25 - 6) / 2 = 9 */
        for (int y = 2; y < 2 + DK_PARAM_ROW_H; y++)
            for (int x = 3 + 26; x < 3 + 26 + 25; x++)
                want[y][x] ^= 1;
        set(want, 3 + 52 + 11, 2 + 7, 1); /* no label: the knob only */
        same();
    }

    /* A row in a box of DK_PARAM_ROW_H rows shows the whole highlight, descender row included: the selected cell's last column of
       the box is inverted on every row 0 .. ROW_H - 1 (nothing of it clipped) and the row under the box stays clear. */
    {
        dk_param_cell row[2] = {cell, cell};
        row[0].selected = 0;
        row[1].selected = 1;
        row[1].value_text = "g";
        clear();
        dk_param_row_draw(at(&c, 0, 0, W, DK_PARAM_ROW_H), row, 2, 0, 0);
        for (int y = 0; y < DK_PARAM_ROW_H; y++)
            assert(px[y][DK_PARAM_CELL_PITCH + DK_PARAM_CELL_W - 1] == 1);
        assert(px[DK_PARAM_ROW_H][DK_PARAM_CELL_PITCH + DK_PARAM_CELL_W - 1] == 0);
        /* the g's descender row lies in the highlight (inverted away over the g's 6 columns) */
        assert(px[DK_PARAM_TEXT_Y + 6][DK_PARAM_CELL_PITCH + 9] == 0);
    }

    /* A label wider than the cell is cut to the whole characters that fit (4 of 5: 24 wide, centred at (25 - 24) / 2 = 0) and stays in its cell: nothing is
       drawn at or beyond the cell's right edge (x 10 + 25). */
    clear();
    cell.selected = 0;
    cell.label = "ABCDE"; /* 30 wide */
    dk_param_cell_draw(at(&c, 10, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    set(want, 10 + 11, 7, 1);
    box(10, 19, 10 + 23, 24);
    same();
    for (int y = 0; y < H; y++)
        for (int x = 10 + 25; x < W; x++)
            assert(px[y][x] == 0);

    /* A text longer than the looked-at limit is cut the same way and does not overrun. */
    clear();
    cell.label = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    dk_param_cell_draw(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    set(want, 11, 7, 1);
    box(0, 19, 23, 24);
    same();

    /* A cell with no glyph draws the default knob through the encoder widget at the value mapped to 0..127 (0 in -10..10 is 64); with no default knob, nothing. */
    clear();
    cell.glyph = 0;
    cell.label = 0;
    cell.min = -10;
    cell.max = 10;
    cell.value = 0;
    dk_encoder_draw(at(&c, 4, 0, DK_PARAM_KNOB_W, DK_PARAM_KNOB_H), DK_PLACE_CENTER, &g3, 64);
    memcpy(want, px, sizeof want);
    memset(px, 0, sizeof px);
    dk_param_cell_draw(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, &g3, 0);
    same();
    clear();
    dk_param_cell_draw(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    same();

    /* Partly outside the canvas: only the pixels inside it are drawn. At (90, 45) the label starts at row 64, below the canvas, so only the
       knob pixel is left. */
    clear();
    cell.glyph = &g3;
    cell.label = "AB";
    cell.min = 0;
    cell.max = 127;
    cell.value = 0;
    dk_param_cell_draw(at(&c, 90, 45, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    set(want, 90 + 11, 45 + 7, 1);
    same();
    /* A cell that lies wholly left of and above the canvas leaves it untouched. */
    clear();
    dk_param_cell_draw(at(&c, -20, -10, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    same();
    /* Past the right edge: the label box is cut at column 98. */
    clear();
    dk_param_cell_draw(at(&c, 85, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &cell, 0, 0);
    set(want, 85 + 11, 7, 1);
    box(85 + 6, 19, 98, 24);
    same();

    /* Nothing for a missing canvas, cell or text. */
    dk_param_cell_draw(0, &cell, 0, 0);
    dk_param_cell_draw(&c, 0, 0, 0);
    dk_param_row_draw(&c, &cell, 0, 0, 0);

    /* a picture of the caller's own draws the knob box in place of the glyph; the plain draw has none */
    {
        int token = 0;
        dk_param_cell m = dk_param_cell_make("AB", &g3, 0, 0, 127);
        clear();
        dk_param_cell_draw_picture(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &m, picture,
                                   &token, 0, 0);
        assert(picture_w == DK_PARAM_CELL_W && picture_arg == &token);
        picture_w = 0;
        dk_param_cell_draw(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &m, 0, 0);
        assert(picture_w == 0);
    }

    /* the constructor zeroes what it is not given */
    {
        dk_param_cell m = dk_param_cell_make("AB", &g3, 5, 1, 9);
        assert(m.value_text == 0 && m.selected == 0 && m.state == DK_CELL_NORMAL);
        assert(m.label && m.glyph == &g3 && m.value == 5 && m.min == 1 && m.max == 9);
    }

    /* a cell filled field by field on the stack (the stack held 0xA5 bytes): the value struct holds no function pointer, so the fields not set cannot be called */
    {
        dk_param_cell p;
        memset(&p, 0xA5, sizeof p);
        p.label = "AB";
        p.value_text = 0;
        p.glyph = 0;
        p.value = 0;
        p.min = 0;
        p.max = 127;
        p.selected = 0;
        p.state = DK_CELL_NORMAL;
        clear();
        dk_param_cell_draw(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &p, 0, 0);
    }

    /* a style made by the stock constructor and changed in a field is honoured: the text sits where `text_y` puts it */
    {
        dk_param_row_style custom = dk_param_row_style_stock();
        dk_param_cell m = dk_param_cell_make("AB", 0, 0, 0, 127);
        custom.text_y = 2;
        clear();
        dk_param_cell_draw(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &m, 0, &custom);
        assert(px[2][11] == 1);
    }

    /* the style crosses into the system package, which reads its size on every call: a style not made by the constructor (here all zero) is refused loudly, not drawn with
       garbage. The hosted build aborts; a child process shows it. */
    {
        pid_t child = fork();
        int status = 0;
        assert(child >= 0);
        if (child == 0) {
            dk_param_row_style bad;
            dk_param_cell m = dk_param_cell_make("AB", 0, 0, 0, 127);
            memset(&bad, 0, sizeof bad);
            dk_param_cell_draw(at(&c, 0, 0, DK_PARAM_CELL_W, DK_PARAM_ROW_H), &m, 0, &bad);
            _exit(0);
        }
        assert(waitpid(child, &status, 0) == child);
        assert(WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT);
    }

    /* an older module's smaller style keeps working: the package reads the first `size` bytes and takes every field beyond them from the stock style. No style has grown yet, so the loader
       is shown on a struct that has: version 1 of it is {size, a}, the runtime's is {size, a, b} with the stock b = 7 */
    {
        struct grown {
            uint32_t size;
            int32_t a, b;
        } old = {8, 3, 99}, full = {12, 4, 5}, out;
        out = (struct grown){12, 1, 7};
        assert(dk_ui_style_load(&out, sizeof out, &old, 8, "t"));
        assert(out.a == 3 &&
               out.b == 7); /* b was beyond the old size: stock, not the 99 in the caller's bytes */
        out = (struct grown){12, 1, 7};
        assert(dk_ui_style_load(&out, sizeof out, &full, 8, "t"));
        assert(out.a == 4 && out.b == 5);
    }
    /* a style below the first version's size is refused, here a one-field size on the real row style */
    {
        pid_t child = fork();
        int status = 0;
        assert(child >= 0);
        if (child == 0) {
            dk_param_row_style small = dk_param_row_style_stock();
            dk_param_cell m = dk_param_cell_make("AB", 0, 0, 0, 127);
            small.size = DK_PARAM_ROW_STYLE_SIZE_V1 - 1;
            dk_param_row_draw(&c, &m, 1, 0, &small);
            _exit(0);
        }
        assert(waitpid(child, &status, 0) == child);
        assert(WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT);
    }

    /* the page's grid is checked the same way, and a grid made by the constructor draws its cells where its fields say */
    {
        dk_param_page_style one = dk_param_page_style_stock();
        dk_param_cell m = dk_param_cell_make("AB", 0, 0, 0, 127);
        pid_t child;
        int status = 0;
        one.cols = 1;
        one.rows = 1;
        one.x = 0;
        one.y = 0;
        clear();
        dk_param_page_draw(&c, &m, 1, 0, &one, 0);
        assert(px[DK_PARAM_TEXT_Y][6] == 1); /* the label of the one cell, at the page origin */
        child = fork();
        assert(child >= 0);
        if (child == 0) {
            dk_param_page_style bad;
            memset(&bad, 0, sizeof bad);
            dk_param_page_draw(&c, &m, 1, 0, &bad, 0);
            _exit(0);
        }
        assert(waitpid(child, &status, 0) == child);
        assert(WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT);
    }
    return 0;
}
