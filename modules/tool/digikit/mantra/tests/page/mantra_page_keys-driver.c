/* Host test of the device page: how it opens, and its keys. */
#undef NDEBUG
#include "fakes/fake-page.h"

static void the_shortcut_toggles_the_page(void)
{
    begin();
    assert(view_toggles == 1 && "the shortcut opens it by toggle");
    mantra_page_open(0, 0);
    assert(view_toggles == 2 && "and each press toggles again");
}

static void no_is_not_used(void)
{
    begin();
    assert(key(DK_KEY_NO, 1) == 0 && key(DK_KEY_NO, 0) == 0 &&
           "NO is the pool's: the page leaves it");
}

static void a_key_the_page_does_not_use_goes_on(void)
{
    begin();
    const uint32_t unused[] = {DK_KEY_PLAY, DK_KEY_STOP, DK_KEY_RECORD, DK_KEY_TRK,
                               DK_KEY_FUNC, DK_KEY_UP,   DK_KEY_TRIG1,  DK_KEY_TRIG16,
                               DK_KEY_ENC1, DK_KEY_PAGE, DK_KEY_YES};
    for (uint32_t i = 0; i < sizeof unused / sizeof unused[0]; ++i) {
        assert(key(unused[i], 1) == 0 && "the press is not used");
        assert(key(unused[i], 0) == 0 && "nor the release");
    }
    assert(view_is_open && fake_settings.puts == 0);
}

static uint32_t dots_lit(void)
{
    uint32_t dots = 0;
    for (uint32_t y = 8; y < FAKE_H; ++y) /* below the title strip */
        for (uint32_t x = 125; x < 128; ++x)
            dots += canvas.px[y][x];
    return dots;
}

static void parameters_three_and_four_are_on_a_second_page(void)
{
    begin();
    assert(key(DK_KEY_RIGHT, 1) == 0 && key(DK_KEY_LEFT, 1) == 0 &&
           "a generator of two parameters has no second page: the keys are not used");
    frame();
    assert(dots_lit() == 0 && "no page dots");
    nudge(1, 1);
    assert(key(DK_KEY_LEFT, 1) == 1 && key(DK_KEY_LEFT, 0) == 1 && "the first page is the end");
    frame();
    assert(fake_has_text(&canvas, "Aa") && fake_has_text(&canvas, "Bb") &&
           "LEFT on the first page stays on it");
    assert(key(DK_KEY_RIGHT, 1) == 1 && key(DK_KEY_RIGHT, 0) == 1);
    frame();
    assert(fake_has_text(&canvas, "Cc") && fake_has_text(&canvas, "Dd") &&
           !fake_has_text(&canvas, "Aa") && !fake_has_text(&canvas, "Gen") &&
           !fake_has_text(&canvas, "On") && "nothing of the first page is repeated");
    assert(dots_lit() > 0 && "the page dots, at the right edge");
    assert(canvas.glyph_count == 2 && "two cells: the third and fourth parameter");
    nudge(1, 1);
    assert(stored(0).values[3] == 6 && stored(0).values[0] == 1 &&
           "B is the fourth parameter on the second page");
    nudge(0, 1);
    assert(stored(0).values[2] == 1 && "A is the third");
    spin(2, 1);
    assert(stored(0).values[3] == 6 && stored(0).values[1] == 2 && "C is empty");
    assert(key(DK_KEY_RIGHT, 1) == 1 && "the last page is the end");
    frame();
    assert(fake_has_text(&canvas, "Dd"));
    assert(key(DK_KEY_LEFT, 1) == 1);
    frame();
    assert(fake_has_text(&canvas, "Aa") && "LEFT moves back");
    nudge(1, -1);
    assert(key(DK_KEY_RIGHT, 1) == 0 && "and a generator with one page is back where it was");
}

int main(void)
{
    the_shortcut_toggles_the_page();
    no_is_not_used();
    a_key_the_page_does_not_use_goes_on();
    parameters_three_and_four_are_on_a_second_page();
    return 0;
}
