/* learn_screen: see learn_screen.h. */
#include "learn_screen.h"

void learn_screen_draw(const dk_canvas *c, const learn_screen *screen)
{
    const dk_title_bar_plain_style style = dk_title_bar_plain_style_over_page();
    const uint32_t steps = screen->step ? LEARN_STEPS : 0;
    dk_sub_canvas squares = dk_title_bar_plain_draw(c, screen->icon, screen->words,
                                                    dk_page_dots_steps_width(steps), &style);
    dk_page_dots_steps_draw(&squares.canvas, screen->step ? screen->step - 1 : 0, steps, 0);
}
