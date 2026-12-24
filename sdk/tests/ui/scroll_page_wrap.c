/* Checks the wrapping of the text page (runtime/apps/ui-components/src/scroll_page.h) over a fake canvas that measures the digikit small font as the firmware does (the glyph widths plus one spacing
   between neighbours; SMALL_WIDTHS and SMALL_SPACING come from the font's metrics): the rows of a line, joined, give back every character of it, and no row is wider than the screen. A row that the
   wrap measured short is cut by the row draw, which loses its last words. */
#include <assert.h>
#include <string.h>
#include <dk/core/path.h>
#include <dk/platform/canvas.h>
#include "scroll_page.h"

enum { WIDTH = 128, ROWS = 64, FIRST = 0x20 };
static char joined[1024];
static const char *line;

uint32_t dk_time_blocks(void)
{
    return 0;
}

static int32_t text_width(const dk_canvas *self, const char *s)
{
    int32_t w = 0;
    (void)self;
    for (uint32_t i = 0; s[i]; i++)
        w += SMALL_WIDTHS[s[i] - FIRST] - '0' + (i ? SMALL_SPACING : 0);
    return w;
}
static void text(const dk_canvas *self, int32_t x, int32_t y, const char *s)
{
    (void)x;
    (void)y;
    assert(text_width(self, s) <= WIDTH);
    assert(strlen(joined) + strlen(s) < sizeof joined);
    strcat(joined, s);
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

static void text_in(const dk_canvas *self, int32_t x, int32_t y, dk_font f, const char *s)
{
    (void)f;
    text(self, x, y, s);
}
static int32_t text_width_in(const dk_canvas *self, dk_font f, const char *s)
{
    (void)f;
    return text_width(self, s);
}
static int32_t text_height_in(const dk_canvas *self, dk_font f)
{
    (void)self;
    (void)f;
    return 6;
}

static uint32_t count(void *arg)
{
    (void)arg;
    return 1;
}
static const char *line_of(void *arg, uint32_t i)
{
    (void)arg;
    (void)i;
    return line;
}

/* the spaces of a break are the only characters a wrap may drop */
static void unspaced(char *out, const char *s)
{
    for (; *s; s++)
        if (*s != ' ')
            *out++ = *s;
    *out = 0;
}

static void keeps_every_character(const char *s)
{
    const dk_page_lines lines = {count, line_of, 0};
    dk_canvas c;
    char want[1024], got[1024];
    memset(&c, 0, sizeof c);
    c.width = WIDTH;
    c.height = ROWS * 8;
    c.text = text;
    c.fill_rect = fill;
    c.invert_rect = invert;
    c.text_width = text_width;
    c.text_in = text_in;
    c.text_width_in = text_width_in;
    c.text_height_in = text_height_in;
    line = s;
    joined[0] = 0;
    assert(dk_scroll_page_draw(&c, &lines, 0) == ROWS);
    unspaced(want, s);
    unspaced(got, joined);
    assert(strcmp(got, want) == 0);
}

int main(void)
{
    static const char part[] = "MY DRUM KITS/1 OF 11 takes, l.i.v.e; 1!/";
    char path[DK_PATH_MAX + 1];
    keeps_every_character(
        "THIS MODULE DOES NOT FIT: IT NEEDS 12 KB OF 11 KB LEFT, AND 1 OF 1 SLOTS IS IN USE");
    for (uint32_t i = 0; i < DK_PATH_MAX; i++)
        path[i] = part[i % (sizeof part - 1)];
    path[DK_PATH_MAX] = 0;
    keeps_every_character(path);
    return 0;
}
