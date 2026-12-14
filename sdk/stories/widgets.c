/* Stories of the SDK components under <dk/ui/>: the page widgets (encoder, level, tune, slot, zoom, value_glyph, and <dk/page/widgets.h>), the drawn components (title_bar,
   selection_row, hint_strip, page_dots, value_bar, scrollbar) and the sub-canvas. One file, because the on-device viewer (tests/fixtures/modules/design-stories) lists its sources.
   The `-contract` story of each component is the one the viewer draws on real firmware (text included). */
#include <dk/page/widgets.h>
#include <dk/ui/hint_strip.h>
#include <dk/ui/page_dots.h>
#include <dk/ui/scrollbar.h>
#include <dk/ui/selection_row.h>
#include <dk/ui/sub_canvas_c.h>
#include <dk/ui/title_bar.h>
#include <dk/ui/value_bar.h>
#include "stories.h"

static void encoder_min(const dk_canvas *c)
{
    dk_encoder_draw(c, dk_story_glyph("widget/knob"), 40, 18, 0);
}
static void encoder_mid(const dk_canvas *c)
{
    dk_encoder_draw(c, dk_story_glyph("widget/knob"), 40, 18, 64);
}
static void encoder_max(const dk_canvas *c)
{
    dk_encoder_draw(c, dk_story_glyph("widget/knob"), 40, 18, 127);
}
/* above the range: clamps to the last frame */
static void encoder_clamp(const dk_canvas *c)
{
    dk_encoder_draw(c, dk_story_glyph("widget/knob"), 40, 18, 9999);
}
/* the knob clipped by the canvas on the left and bottom edges (the first and last knob), two whole ones between */
static void encoder_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/knob");
    dk_encoder_draw(c, g, -8, 18, 0);
    dk_encoder_draw(c, g, 27, 18, 42);
    dk_encoder_draw(c, g, 51, 18, 84);
    dk_encoder_draw(c, g, 75, (int32_t)c->height - 9, 127);
}
/* a NULL glyph draws nothing: the box is only marked */
static void encoder_null_glyph(const dk_canvas *c)
{
    c->frame_rect(39, 17, 57, 35, 1);
    dk_encoder_draw(c, 0, 40, 18, 64);
}

static void level_min(const dk_canvas *c)
{
    dk_level_draw(c, dk_story_glyph("widget/fader"), 40, 18, 0);
}
static void level_mid(const dk_canvas *c)
{
    dk_level_draw(c, dk_story_glyph("widget/fader"), 40, 18, 64);
}
static void level_max(const dk_canvas *c)
{
    dk_level_draw(c, dk_story_glyph("widget/fader"), 40, 18, 127);
}
static void level_null_glyph(const dk_canvas *c)
{
    c->frame_rect(39, 17, 57, 35, 1);
    dk_level_draw(c, 0, 40, 18, 64);
}
static void level_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/fader");
    for (unsigned i = 0; i < 4; i++)
        dk_level_draw(c, g, 3 + (int)i * 24, 18, i * 42);
}

static void tune_zero(const dk_canvas *c)
{
    dk_tune_draw(c, dk_story_glyph("widget/tune"), 40, 18, 0);
}
static void tune_negative(const dk_canvas *c)
{
    dk_tune_draw(c, dk_story_glyph("widget/tune"), 40, 18, -56);
}
static void tune_null_glyph(const dk_canvas *c)
{
    c->frame_rect(39, 17, 57, 35, 1);
    dk_tune_draw(c, 0, 40, 18, 20);
}
static void tune_limits(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/tune");
    dk_tune_draw(c, g, 20, 18, -1000);
    dk_tune_draw(c, g, 62, 18, 1000);
}
static void tune_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/tune");
    static const int eighths[] = {-192, -56, 0, 20, 192};
    for (unsigned i = 0; i < 5; i++)
        dk_tune_draw(c, g, 3 + (int)i * 19, 18, eighths[i]);
}

static void slot_empty(const dk_canvas *c)
{
    dk_slot_draw(c, dk_story_glyph("play/slot"), 38, 18, 0, DK_SLOT_EMPTY);
}
static void slot_ready(const dk_canvas *c)
{
    dk_slot_draw(c, dk_story_glyph("play/slot"), 38, 18, 42, DK_SLOT_READY);
}
static void slot_loading(const dk_canvas *c)
{
    dk_slot_draw(c, dk_story_glyph("play/slot"), 38, 18, 0, DK_SLOT_LOADING);
}
static void slot_missing(const dk_canvas *c)
{
    dk_slot_draw(c, dk_story_glyph("play/slot"), 38, 18, 7, DK_SLOT_MISSING);
}
static void slot_null_glyph(const dk_canvas *c)
{
    c->frame_rect(37, 17, 60, 35, 1);
    dk_slot_draw(c, 0, 38, 18, 42, DK_SLOT_READY);
}
/* every state, one digit and two, and a slot past 99 (clamps) */
static void slot_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("play/slot");
    dk_slot_draw(c, g, 2, 4, 0, DK_SLOT_EMPTY);
    dk_slot_draw(c, g, 38, 4, 5, DK_SLOT_READY);
    dk_slot_draw(c, g, 74, 4, 150, DK_SLOT_READY);
    dk_slot_draw(c, g, 2, 30, 0, DK_SLOT_LOADING);
    dk_slot_draw(c, g, 38, 30, 7, DK_SLOT_MISSING);
}

static void zoom_one(const dk_canvas *c)
{
    dk_zoom_draw(c, dk_story_glyph("play/zoom"), 49, 22, 256);
}
static void zoom_fraction(const dk_canvas *c)
{
    dk_zoom_draw(c, dk_story_glyph("play/zoom"), 49, 22, 362);
}
static void zoom_large(const dk_canvas *c)
{
    dk_zoom_draw(c, dk_story_glyph("play/zoom"), 49, 22, 512 * 256);
}
static void zoom_max(const dk_canvas *c)
{
    dk_zoom_draw(c, dk_story_glyph("play/zoom"), 49, 22, 20000u * 256);
}
static void zoom_null_glyph(const dk_canvas *c)
{
    c->frame_rect(37, 17, 60, 35, 1);
    dk_zoom_draw(c, 0, 49, 22, 256);
}
static void zoom_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("play/zoom");
    dk_zoom_draw(c, g, 25, 10, 256);
    dk_zoom_draw(c, g, 74, 10, 395);
    dk_zoom_draw(c, g, 25, 34, 512 * 256);
    dk_zoom_draw(c, g, 74, 34, 20000u * 256);
}

static void value_glyph_clamp(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/knob-bipolar");
    dk_value_glyph_draw(c, g, 20, 18, -500, -127, 127);
    dk_value_glyph_draw(c, g, 42, 18, 0, -127, 127);
    dk_value_glyph_draw(c, g, 64, 18, 500, -127, 127);
}
static void value_glyph_null_glyph(const dk_canvas *c)
{
    c->frame_rect(39, 17, 57, 35, 1);
    dk_value_glyph_draw(c, 0, 40, 18, 0, -127, 127);
}
static void value_glyph_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/knob-bipolar");
    for (int i = 0; i < 4; i++)
        dk_value_glyph_draw(c, g, 3 + i * 24, 18, -127 + i * 85, -127, 127);
}

/* the widgets of <dk/page/widgets.h> side by side, as a shot page lays them out */
static void widgets_all(const dk_canvas *c)
{
    dk_tune_draw(c, dk_story_glyph("widget/tune"), 2, 0, 24);
    dk_encoder_draw(c, dk_story_glyph("widget/knob"), 29, 1, 90);
    dk_level_draw(c, dk_story_glyph("widget/fader"), 52, 1, 50);
    dk_slot_draw(c, dk_story_glyph("play/slot"), 76, 0, 12, DK_SLOT_READY);
    dk_zoom_draw(c, dk_story_glyph("play/zoom"), 49, 30, 300);
}

/* --- drawn components --- */

static void title_bar_short(const dk_canvas *c)
{
    dk_title_bar_draw(c, 0, "SAMPLES");
}
static void title_bar_empty(const dk_canvas *c)
{
    dk_title_bar_draw(c, 0, "");
}
static void title_bar_long(const dk_canvas *c)
{
    dk_title_bar_draw(c, 0, "A TITLE MUCH TOO LONG FOR THE BAR");
}
static void title_bar_contract(const dk_canvas *c)
{
    dk_title_bar_draw(c, 0, "PRESET MANAGER");
    dk_title_bar_draw(c, 20, "SHORT");
}

static void selection_row_plain(const dk_canvas *c)
{
    dk_selection_row_draw(c, 0, 0, 10, 99, "KICK", 0);
    dk_selection_row_draw(c, 0, 0, 21, 99, "SNARE", 1);
}
static void selection_row_icon(const dk_canvas *c)
{
    dk_selection_row_draw(c, dk_story_glyph("nav/enter"), 0, 10, 99, "SETTINGS", 0);
    dk_selection_row_draw(c, dk_story_glyph("nav/enter"), 0, 21, 99, "TRACKS", 1);
}
static void selection_row_long(const dk_canvas *c)
{
    dk_selection_row_draw(c, 0, 0, 10, 99, "A NAME THAT DOES NOT FIT THE ROW AT ALL", 1);
}
static void selection_row_contract(const dk_canvas *c)
{
    dk_selection_row_draw(c, dk_story_glyph("nav/enter"), 0, 0, 99, "ONE", 0);
    dk_selection_row_draw(c, dk_story_glyph("nav/enter"), 0, 11, 99, "TWO", 1);
    dk_selection_row_draw(c, 0, 0, 22, 99, "THREE", 0);
    dk_selection_row_draw(c, 0, 0, 33, 99, "", 1);
}

/* a canvas without `glyph`: a row with an icon draws its text only */
static void selection_row_no_glyph(const dk_canvas *c)
{
    dk_canvas bare = *c;
    bare.glyph = 0;
    dk_selection_row_draw(&bare, dk_story_glyph("nav/enter"), 0, 10, 99, "NO GLYPH CALL", 1);
}

static void hint_strip_short(const dk_canvas *c)
{
    dk_hint_strip_draw(c, "YES  NO");
}
static void hint_strip_empty(const dk_canvas *c)
{
    dk_hint_strip_draw(c, "");
}
static void hint_strip_long(const dk_canvas *c)
{
    dk_hint_strip_draw(c, "A HINT LINE FAR LONGER THAN THE SCREEN WIDTH ALLOWS");
}
static void hint_strip_contract(const dk_canvas *c)
{
    dk_hint_strip_draw(c, "PLAY: AUDITION  NO: BACK");
}

static void page_dots_one(const dk_canvas *c)
{
    dk_page_dots_draw(c, 90, 26, 0, 1);
}
static void page_dots_first(const dk_canvas *c)
{
    dk_page_dots_draw(c, 90, 26, 0, 4);
}
static void page_dots_last(const dk_canvas *c)
{
    dk_page_dots_draw(c, 90, 26, 3, 4);
}
static void page_dots_many(const dk_canvas *c)
{
    dk_page_dots_draw(c, 90, 26, 3, 6);
}
static void page_dots_none(const dk_canvas *c)
{
    c->frame_rect(88, 4, 94, 50, 1); /* the column's place: nothing inside */
    dk_page_dots_draw(c, 90, 26, 0, 0);
}
/* more pages than rows: the first ones that fit are drawn */
static void page_dots_huge(const dk_canvas *c)
{
    dk_page_dots_draw(c, 90, 32, 2, 0xffffffffu);
}
static void page_dots_contract(const dk_canvas *c)
{
    dk_page_dots_draw(c, 30, 26, 0, 4);
    dk_page_dots_draw(c, 60, 26, 2, 5);
    dk_page_dots_draw(c, 90, 26, 9, 3);
}

static void value_bar_empty(const dk_canvas *c)
{
    dk_value_bar_draw(c, 20, 22, 60, 0, 127);
}
static void value_bar_half(const dk_canvas *c)
{
    dk_value_bar_draw(c, 20, 22, 60, 64, 127);
}
static void value_bar_full(const dk_canvas *c)
{
    dk_value_bar_draw(c, 20, 22, 60, 127, 127);
}
static void value_bar_over(const dk_canvas *c)
{
    dk_value_bar_draw(c, 20, 22, 60, 500, 127);
}
static void value_bar_contract(const dk_canvas *c)
{
    dk_value_bar_draw(c, 4, 6, 90, 0, 127);
    dk_value_bar_draw(c, 4, 18, 90, 1, 127);
    dk_value_bar_draw(c, 4, 30, 90, 64, 127);
    dk_value_bar_draw(c, 4, 42, 90, 127, 127);
}

static void scrollbar_top(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 90, 4, 44, 0, 4, 12);
}
static void scrollbar_middle(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 90, 4, 44, 4, 4, 12);
}
static void scrollbar_bottom(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 90, 4, 44, 99, 4, 12);
}
static void scrollbar_nothing(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 90, 4, 44, 0, 4, 4);
}
/* h below 5: nothing; h of 5: the smallest bar */
static void scrollbar_short(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 80, 4, 4, 0, 4, 12);
    dk_scrollbar_draw(c, 90, 4, 5, 1, 4, 12);
}
/* visible 0: the thumb is its one-row minimum at the offset */
static void scrollbar_no_visible(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 90, 4, 44, 6, 0, 12);
}
static void scrollbar_tiny_thumb(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 90, 4, 44, 300, 1, 1000);
}
/* a list: four rows of a selection row with the bar beside them */
static void scrollbar_contract(const dk_canvas *c)
{
    static const char *names[] = {"KICK", "SNARE", "HAT", "CLAP"};
    for (int i = 0; i < 4; i++)
        dk_selection_row_draw(c, 0, 0, i * 11, 92, names[i], i == 1);
    dk_scrollbar_draw(c, 95, 0, 44, 2, 4, 10);
    dk_value_bar_draw(c, 0, 46, 60, 30, 100);
}

/* --- sub-canvas --- */

/* The marker: the box's outline, one pixel outside it. */
static void mark(const dk_canvas *c, int x, int y, int w, int h)
{
    c->frame_rect(x - 1, y - 1, x + w, y + h, 1);
}

/* rectangles that cross each of the four edges */
static void sub_canvas_fill(const dk_canvas *c)
{
    dk_sub_canvas sub;
    const dk_canvas *box = dk_sub_canvas_open(&sub, c, 30, 14, 40, 24);
    mark(c, 30, 14, 40, 24);
    box->fill_rect(-10, 8, 6, 12, 1);  /* left */
    box->fill_rect(34, 8, 50, 12, 1);  /* right */
    box->fill_rect(18, -10, 22, 5, 1); /* top */
    box->fill_rect(18, 18, 22, 40, 1); /* bottom */
    box->invert_rect(-5, -5, 3, 3);    /* the top-left corner: inside part only */
    dk_sub_canvas_close(&sub);
}
/* outlines that leave the box on one side each: only their inside edges show */
static void sub_canvas_frame(const dk_canvas *c)
{
    dk_sub_canvas sub;
    const dk_canvas *box = dk_sub_canvas_open(&sub, c, 30, 14, 40, 24);
    mark(c, 30, 14, 40, 24);
    box->frame_rect(-6, 4, 12, 20, 1);
    box->frame_rect(28, 4, 50, 20, 1);
    box->frame_rect(14, -6, 26, 8, 1);
    box->frame_rect(14, 16, 26, 34, 1);
    dk_sub_canvas_close(&sub);
}
/* a glyph cut by each edge in turn */
static void sub_canvas_glyph(const dk_canvas *c)
{
    dk_sub_canvas sub;
    const dk_glyph *g = dk_story_glyph("widget/knob");
    const dk_canvas *box = dk_sub_canvas_open(&sub, c, 30, 14, 40, 24);
    mark(c, 30, 14, 40, 24);
    if (g) {
        box->glyph(g, 12, -9, 4);
        box->glyph(g, 12, 32, 4);
        box->glyph(g, 12, 11, -9);
        box->glyph(g, 12, 11, 16);
    }
    dk_sub_canvas_close(&sub);
}
/* text drawn by whole characters: a character that does not fit is left out */
static void sub_canvas_text(const dk_canvas *c)
{
    dk_sub_canvas sub;
    const dk_canvas *box = dk_sub_canvas_open(&sub, c, 30, 14, 40, 24);
    mark(c, 30, 14, 40, 24);
    box->text(-8, 1, "LEFT EDGE");
    box->text(14, 8, "RIGHT EDGE");
    box->text(2, 15, "INSIDE");
    box->text(26, 15, "TOP");
    box->text(2, -3, "ABOVE"); /* a character cut by the top or bottom edge is not drawn at all */
    box->text(26, 20, "BELOW");
    dk_sub_canvas_close(&sub);
}
/* a box on a box: the inner one clips to the outer */
static void sub_canvas_nested(const dk_canvas *c)
{
    dk_sub_canvas outer, inner;
    const dk_canvas *a = dk_sub_canvas_open(&outer, c, 20, 8, 60, 36);
    const dk_canvas *b;
    mark(c, 20, 8, 60, 36);
    b = dk_sub_canvas_open(&inner, a, 40, 20, 40,
                           30); /* sticks out of the outer box on the right and bottom */
    b->fill_rect(0, 0, 39, 29, 1);
    b->fill_rect(4, 4, 35, 25, 0);
    b->text(6, 8, "NESTED");
    dk_sub_canvas_close(&inner);
    a->frame_rect(0, 0, 8, 8, 1); /* the outer box is current again */
    dk_sub_canvas_close(&outer);
}
/* a component in a box: the same bar in a box that cuts it, and the contract of the box's size */
static void sub_canvas_contract(const dk_canvas *c)
{
    dk_sub_canvas sub;
    const dk_canvas *box = dk_sub_canvas_open(&sub, c, 14, 10, 70, 30);
    mark(c, 14, 10, 70, 30);
    dk_value_bar_draw(box, 4, 4, 80, 100, 127); /* 80 wide: cut at the right edge */
    dk_value_bar_draw(box, 4, 24, 40, 64, 127); /* 7 high from row 24: cut at the bottom */
    box->text(30, 14, "HELLO WORLD");
    dk_sub_canvas_close(&sub);
    c->text(1, 46, "OUTSIDE");
}

static const dk_story stories[] = {
    {"encoder-min", encoder_min, 0},
    {"encoder-mid", encoder_mid, 0},
    {"encoder-max", encoder_max, 0},
    {"encoder-clamp", encoder_clamp, 0},
    {"encoder-contract", encoder_contract, "encoder"},
    {"encoder-null-glyph", encoder_null_glyph, 0},
    {"level-min", level_min, 0},
    {"level-mid", level_mid, 0},
    {"level-max", level_max, 0},
    {"level-contract", level_contract, "level"},
    {"level-null-glyph", level_null_glyph, 0},
    {"tune-zero", tune_zero, 0},
    {"tune-negative", tune_negative, 0},
    {"tune-null-glyph", tune_null_glyph, 0},
    {"tune-limits", tune_limits, 0},
    {"tune-contract", tune_contract, "tune"},
    {"slot-empty", slot_empty, 0},
    {"slot-ready", slot_ready, 0},
    {"slot-loading", slot_loading, 0},
    {"slot-missing", slot_missing, 0},
    {"slot-null-glyph", slot_null_glyph, 0},
    {"slot-contract", slot_contract, "slot"},
    {"zoom-one", zoom_one, 0},
    {"zoom-fraction", zoom_fraction, 0},
    {"zoom-large", zoom_large, 0},
    {"zoom-max", zoom_max, 0},
    {"zoom-null-glyph", zoom_null_glyph, 0},
    {"zoom-contract", zoom_contract, "zoom"},
    {"value-glyph-clamp", value_glyph_clamp, 0},
    {"value-glyph-null-glyph", value_glyph_null_glyph, 0},
    {"value-glyph-contract", value_glyph_contract, "value_glyph"},
    {"widgets-all", widgets_all, 0},
    {"title-bar-short", title_bar_short, 0},
    {"title-bar-empty", title_bar_empty, 0},
    {"title-bar-long", title_bar_long, 0},
    {"title-bar-contract", title_bar_contract, "title_bar"},
    {"selection-row-plain", selection_row_plain, 0},
    {"selection-row-icon", selection_row_icon, 0},
    {"selection-row-long", selection_row_long, 0},
    {"selection-row-no-glyph", selection_row_no_glyph, 0},
    {"selection-row-contract", selection_row_contract, "selection_row"},
    {"hint-strip-short", hint_strip_short, 0},
    {"hint-strip-empty", hint_strip_empty, 0},
    {"hint-strip-long", hint_strip_long, 0},
    {"hint-strip-contract", hint_strip_contract, "hint_strip"},
    {"page-dots-one", page_dots_one, 0},
    {"page-dots-first", page_dots_first, 0},
    {"page-dots-last", page_dots_last, 0},
    {"page-dots-many", page_dots_many, 0},
    {"page-dots-none", page_dots_none, 0},
    {"page-dots-huge", page_dots_huge, 0},
    {"page-dots-contract", page_dots_contract, "page_dots"},
    {"value-bar-empty", value_bar_empty, 0},
    {"value-bar-half", value_bar_half, 0},
    {"value-bar-full", value_bar_full, 0},
    {"value-bar-over", value_bar_over, 0},
    {"value-bar-contract", value_bar_contract, "value_bar"},
    {"scrollbar-top", scrollbar_top, 0},
    {"scrollbar-middle", scrollbar_middle, 0},
    {"scrollbar-bottom", scrollbar_bottom, 0},
    {"scrollbar-nothing", scrollbar_nothing, 0},
    {"scrollbar-short", scrollbar_short, 0},
    {"scrollbar-no-visible", scrollbar_no_visible, 0},
    {"scrollbar-tiny-thumb", scrollbar_tiny_thumb, 0},
    {"scrollbar-contract", scrollbar_contract, "scrollbar"},
    {"sub-canvas-fill", sub_canvas_fill, 0},
    {"sub-canvas-frame", sub_canvas_frame, 0},
    {"sub-canvas-glyph", sub_canvas_glyph, 0},
    {"sub-canvas-text", sub_canvas_text, 0},
    {"sub-canvas-nested", sub_canvas_nested, 0},
    {"sub-canvas-contract", sub_canvas_contract, "sub_canvas_c"},
};

const dk_story *dk_stories_widgets(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
