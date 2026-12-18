/* Checks the decisions of the scrolling text (<dk/ui/components/scroll_text.h>) over a fake canvas that measures 5 pixels a character: the start delay, the step, the pause and the turn at each end,
   a text that fits, a reset, time spent in parts, and what is drawn from the offset (alone and in the filter bar of <dk/ui/components/search_bar.h>). */
#include <assert.h>
#include <string.h>
#include <dk/ui/components/search_bar.h>
#include <dk/ui/components/scroll_text.h>

enum { CHAR_W = 5, STEP = 100, PAUSE = 8 };
static char last_text[40];
static unsigned text_calls;

static void text(const dk_canvas *self, int32_t x, int32_t y, const char *s)
{
    (void)self;
    (void)x;
    (void)y;
    text_calls++;
    strcpy(last_text, s);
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
static dk_canvas root;
static void init_root(void)
{
    memset(&root, 0, sizeof root);
    root.width = 100;
    root.height = 20;
    root.text = text;
    root.fill_rect = fill;
    root.text_width = text_width;
    root.text_in = text_in;
    root.text_width_in = text_width_in;
    root.text_height_in = text_height_in;
}
static const dk_scroll_text_style style = {STEP, PAUSE};

/* `n` whole steps of the text, one call each, in a box of `px` pixels */
static void steps(dk_scroll_text *s, const char *t, int32_t px, int n)
{
    dk_sub_canvas box = dk_canvas_sub(&root, 0, 0, px, 10);
    while (n--)
        dk_scroll_text_advance(&box.canvas, t, s, STEP, &style);
}

int main(void)
{
    /* 20 characters in a box of 10 (50 pixels): the text moves 10 characters */
    const char *t = "ABCDEFGHIJKLMNOPQRST";
    dk_scroll_text s;
    init_root();
    dk_scroll_text_reset(&s);

    /* the text waits at its start for 9 steps (the step of arrival and 8 of pause), then moves one character a step */
    steps(&s, t, 50, 9);
    assert(s.offset == 0);
    steps(&s, t, 50, 1);
    assert(s.offset == 1);
    steps(&s, t, 50, 9);
    assert(s.offset == 10); /* the end: 20 - 10 characters fit */
    /* it waits there as long, then turns and moves back one a step */
    steps(&s, t, 50, 8);
    assert(s.offset == 10);
    steps(&s, t, 50, 1);
    assert(s.offset == 9);
    steps(&s, t, 50, 9);
    assert(s.offset == 0);
    /* and waits at the start again before the next run */
    steps(&s, t, 50, 8);
    assert(s.offset == 0);
    steps(&s, t, 50, 1);
    assert(s.offset == 1);

    /* a reset puts the text back and the wait starts again; resetting twice is the same */
    dk_scroll_text_reset(&s);
    dk_scroll_text_reset(&s);
    assert(s.offset == 0 && s.pause == 0 && !s.forward && s.carry_ms == 0);
    steps(&s, t, 50, 9);
    assert(s.offset == 0);

    /* time is spent in parts: 2.5 steps leave half a step for the next call */
    dk_scroll_text_reset(&s);
    {
        dk_sub_canvas box = dk_canvas_sub(&root, 0, 0, 50, 10);
        dk_scroll_text_advance(&box.canvas, t, &s, STEP * 5 / 2, &style);
        assert(s.pause == 2 && s.carry_ms == STEP / 2);
        dk_scroll_text_advance(&box.canvas, t, &s, STEP / 2, &style);
        assert(s.pause == 3 && s.carry_ms == 0);
        dk_scroll_text_advance(&box.canvas, t, &s, 0, &style);
        dk_scroll_text_advance(&box.canvas, t, &s, -50, &style);
        assert(s.pause == 3 && s.carry_ms == 0);
    }

    /* a text that fits never moves and the state is not touched */
    dk_scroll_text_reset(&s);
    steps(&s, "SHORT", 50, 100);
    assert(s.offset == 0 && s.pause == 0 && s.carry_ms == 0);
    steps(&s, "ABCDEFGHIJ", 50, 100); /* exactly the room */
    assert(s.offset == 0 && s.pause == 0);
    steps(&s, "", 50, 100);
    steps(&s, 0, 50, 100);
    assert(s.offset == 0 && s.pause == 0);

    /* one more character than fits: moves one character to the end and back */
    dk_scroll_text_reset(&s);
    steps(&s, "ABCDEFGHIJK", 50, 10);
    assert(s.offset == 1 && s.pause == 1);

    /* a style without a step does nothing; no state and no canvas do nothing */
    {
        dk_scroll_text_style none = {0, PAUSE};
        dk_sub_canvas box = dk_canvas_sub(&root, 0, 0, 50, 10);
        dk_scroll_text_reset(&s);
        dk_scroll_text_advance(&box.canvas, t, &s, 1000, &none);
        assert(s.offset == 0 && s.pause == 0 && s.carry_ms == 0);
        dk_scroll_text_advance(&box.canvas, t, 0, 1000, &style);
        dk_scroll_text_advance(0, t, &s, 1000, &style);
        dk_scroll_text_reset(0);
        dk_scroll_text_step(0, 20, 10, PAUSE);
    }

    /* drawing: from the offset, cut to the box by whole characters */
    {
        dk_sub_canvas box = dk_canvas_sub(&root, 0, 0, 50, 10);
        dk_scroll_text_reset(&s);
        text_calls = 0;
        dk_scroll_text_draw(&box.canvas, t, &s);
        assert(text_calls == 1 && !strcmp(last_text, "ABCDEFGHIJ"));
        s.offset = 4;
        dk_scroll_text_draw(&box.canvas, t, &s);
        assert(!strcmp(last_text, "EFGHIJKLMN"));
        s.offset = 10;
        dk_scroll_text_draw(&box.canvas, t, &s);
        assert(!strcmp(last_text, "KLMNOPQRST"));
        s.offset = 19;
        dk_scroll_text_draw(&box.canvas, t, &s);
        assert(!strcmp(last_text, "T"));
        dk_scroll_text_draw(&box.canvas, t, 0); /* no state: from the start */
        assert(!strcmp(last_text, "ABCDEFGHIJ"));
        text_calls = 0;
        dk_scroll_text_draw(&box.canvas, 0, &s);
        dk_scroll_text_draw(0, t, &s);
        assert(text_calls == 0);
    }

    /* the filter bar scrolls its value in the room after the label: 100 px less `FILTER: ` (8 characters) is 12 characters */
    {
        dk_search_bar_style bar = dk_search_bar_style_filter();
        const char *filter = "MACHINE+FX+TOOL+LFO"; /* 19 characters */
        dk_sub_canvas box;
        dk_scroll_text_reset(&s);
        box = dk_search_bar_value_box(&root, &bar);
        assert(box.canvas.width == 100 - 8 * CHAR_W);
        dk_search_bar_draw_scrolling(&root, filter, &s, &bar);
        assert(!strcmp(last_text,
                       "MACHINE+FX+T")); /* the value, cut by the room; the label drew before it */
        for (int i = 0; i < 9 + 7; i++)
            dk_search_bar_advance(&root, filter, &s, &bar, STEP);
        assert(s.offset == 7); /* 19 - 12 characters: the end */
        dk_search_bar_draw_scrolling(&root, filter, &s, &bar);
        assert(!strcmp(last_text, "+FX+TOOL+LFO"));
        /* without a scroll the bar is the plain bar: the value cut at 16 characters */
        dk_search_bar_draw_scrolling(&root, filter, 0, &bar);
        assert(!strcmp(last_text, "FILTER: MACHINE+FX+TOOL+"));
        /* a bar with a hint takes the hint's room off the value's */
        bar.hint = "CLEAR";
        box = dk_search_bar_value_box(&root, &bar);
        assert(box.canvas.width == 100 - 8 * CHAR_W - (5 * CHAR_W + 1));
        /* a quoted bar is the plain bar */
        bar = dk_search_bar_style_stock();
        dk_search_bar_draw_scrolling(&root, "ABC", &s, &bar);
        assert(!strcmp(last_text, "FN+NO: CLEAR"));
        dk_scroll_text_reset(&s);
        dk_search_bar_advance(&root, "ABCDEFGHIJKLMNOPQRSTUVWXYZ", &s, &bar, 10 * STEP);
        assert(s.offset == 0 && s.pause == 0 && s.carry_ms == 0); /* it does not scroll either */
    }
    return 0;
}
