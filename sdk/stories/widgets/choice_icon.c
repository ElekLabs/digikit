/* Stories of the choice icon widget (<dk/ui/widgets/choice_icon.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

/* two discrete parameters, an LFO shape and a wave shape, each showing the icon of every option in turn: the row is the list, the box k the selection k */
static void choice_icon_showcase(const dk_canvas *c)
{
    static const char *const lfo[DK_STORY_CHOICE_OPTIONS] = {"lfo/absn", "lfo/duck", "lfo/hsin",
                                                             "lfo/puls"};
    static const char *const wave[DK_STORY_CHOICE_OPTIONS] = {"wave/sine", "wave/saw",
                                                              "wave/square", "wave/tri"};
    const dk_glyph *shapes[DK_STORY_CHOICE_OPTIONS];
    dk_sub_canvas row[2], col[DK_STORY_CHOICE_OPTIONS];
    dk_layout_rows(c, 2, 0, row);
    for (unsigned r = 0; r < 2; r++) {
        dk_story_choice_family(r == 0 ? lfo : wave, shapes);
        dk_layout_cols(&row[r].canvas, DK_STORY_CHOICE_OPTIONS, 0, col);
        for (unsigned k = 0; k < DK_STORY_CHOICE_OPTIONS; k++)
            dk_choice_icon_draw(&col[k].canvas, DK_PLACE_CENTER, shapes, DK_STORY_CHOICE_OPTIONS,
                                k);
    }
}
/* an index past the last option clamps to it; no options draw nothing */
static void choice_icon_clamp(const dk_canvas *c)
{
    static const char *const wave[DK_STORY_CHOICE_OPTIONS] = {"wave/sine", "wave/saw",
                                                              "wave/square", "wave/tri"};
    const dk_glyph *shapes[DK_STORY_CHOICE_OPTIONS];
    dk_sub_canvas col[2];
    dk_story_choice_family(wave, shapes);
    dk_layout_cols(c, 2, 0, col);
    dk_choice_icon_draw(&col[0].canvas, DK_PLACE_CENTER, shapes, DK_STORY_CHOICE_OPTIONS, 99);
    dk_choice_icon_draw(&col[1].canvas, DK_PLACE_CENTER, shapes, 0, 0);
}

static const dk_story choice_icon_stories[] = {
    {"choice-icon-showcase", choice_icon_showcase, 0,
     "a discrete parameter shows the icon of its selected option: LFO shapes above, wave shapes below",
     DK_STORY_PAGE},
    {"choice-icon-clamp", choice_icon_clamp, 0,
     "an index past the last option clamps to it; no options draw nothing", DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_choice_icon(unsigned *count)
{
    *count = (unsigned)(sizeof choice_icon_stories / sizeof choice_icon_stories[0]);
    return choice_icon_stories;
}
