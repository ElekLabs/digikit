/* learn_screen: see learn_screen.h. */
#include "learn_screen.h"

#include "learn_icons.h"

void learn_screen_draw(const dk_canvas *c, const learn_header *header)
{
    static const dk_glyph *const icons[] = {
        [LEARN_ICON_NONE] = 0,
        [LEARN_ICON_PRESS] = &learn_icon_turn,
        [LEARN_ICON_MOVE] = &learn_icon_move,
        [LEARN_ICON_SAVED] = &learn_icon_tick,
        [LEARN_ICON_WARN] = &learn_icon_warn,
    };
    const dk_title_bar_plain_style style = dk_title_bar_plain_style_over_page();
    const uint32_t steps = header->step ? LEARN_STEPS : 0;
    dk_sub_canvas squares = dk_title_bar_plain_draw(c, icons[header->icon], header->words,
                                                    dk_page_dots_steps_width(steps), &style);
    dk_page_dots_steps_draw(&squares.canvas, header->step ? header->step - 1 : 0, steps, 0);
}
