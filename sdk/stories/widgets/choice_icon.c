/* Stories of the choice icon widget (<dk/ui/widgets/choice_icon.h>). */
#include <dk/ui.h>
#include "../stories.h"

enum { OPTIONS = 4 };

/* a family of options as the glyphs `ids`: the glyph of the module's set for each id */
static void family(const char *const ids[OPTIONS], const dk_glyph *out[OPTIONS])
{
    for (unsigned i = 0; i < OPTIONS; i++)
        out[i] = dk_story_glyph(ids[i]);
}

/* two discrete parameters, an LFO shape and a wave shape, each showing the icon of every option in turn: the row is the list, the box k the selection k */
static void choice_icon_showcase(const dk_canvas *c)
{
    static const char *const lfo[OPTIONS] = {"lfo/absn", "lfo/duck", "lfo/hsin", "lfo/puls"};
    static const char *const wave[OPTIONS] = {"wave/sine", "wave/saw", "wave/square", "wave/tri"};
    const dk_glyph *shapes[OPTIONS];
    dk_sub_canvas row[2], col[OPTIONS];
    dk_layout_rows(c, 2, 0, row);
    for (unsigned r = 0; r < 2; r++) {
        family(r == 0 ? lfo : wave, shapes);
        dk_layout_cols(&row[r].canvas, OPTIONS, 0, col);
        for (unsigned k = 0; k < OPTIONS; k++)
            dk_choice_icon_draw(&col[k].canvas, DK_PLACE_CENTER, shapes, OPTIONS, k);
    }
}
/* an index past the last option clamps to it; no options draw nothing */
static void choice_icon_clamp(const dk_canvas *c)
{
    static const char *const wave[OPTIONS] = {"wave/sine", "wave/saw", "wave/square", "wave/tri"};
    const dk_glyph *shapes[OPTIONS];
    dk_sub_canvas col[2];
    family(wave, shapes);
    dk_layout_cols(c, 2, 0, col);
    dk_choice_icon_draw(&col[0].canvas, DK_PLACE_CENTER, shapes, OPTIONS, 99);
    dk_choice_icon_draw(&col[1].canvas, DK_PLACE_CENTER, shapes, 0, 0);
}
/* the envelope family: the options of an envelope type */
static void choice_icon_contract(const dk_canvas *c)
{
    static const char *const env[OPTIONS] = {"env/ad", "env/adsr", "env/ar", "env/curve"};
    const dk_glyph *shapes[OPTIONS];
    dk_sub_canvas col[OPTIONS];
    family(env, shapes);
    dk_layout_cols(c, OPTIONS, 0, col);
    for (unsigned k = 0; k < OPTIONS; k++)
        dk_choice_icon_draw(&col[k].canvas, DK_PLACE_CENTER, shapes, OPTIONS, k);
}

static const dk_story choice_icon_stories[] = {
    {"choice-icon-showcase", choice_icon_showcase, 0,
     "a discrete parameter shows the icon of its selected option: LFO shapes above, wave shapes below"},
    {"choice-icon-clamp", choice_icon_clamp, 0, "an index past the last option clamps to it; no options draw nothing"},
    {"choice-icon-contract", choice_icon_contract, "choice_icon", "the four options of an envelope parameter"},
};

const dk_story *dk_stories_widgets_choice_icon(unsigned *count)
{
    *count = (unsigned)(sizeof choice_icon_stories / sizeof choice_icon_stories[0]);
    return choice_icon_stories;
}
