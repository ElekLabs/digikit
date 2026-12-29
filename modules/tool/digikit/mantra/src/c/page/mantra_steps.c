/* mantra_steps: see mantra_steps.h. One group of four steps is under each knob.
 * A step that plays is filled, else an outline. The current step has a bar below. */
#include "mantra_steps.h"

#include <dk/ui/ui.h>

enum {
    GROUP_X = 22,
    STEPS_Y = 46,
    STEP_W = 5,
    STEP_H = 8,
    STEP_GAP = 1,
    STEPS_PER_GROUP = 4,
    GROUP_PITCH = DK_PARAM_CELL_PITCH,
    PLAYHEAD_Y = STEPS_Y + STEP_H + 1
};

mantra_steps mantra_steps_make(const track_input *in)
{
    mantra_steps s = {0, 0, PAGE_NO_PLAYHEAD};
    const uint32_t length = in->steps_page < 0 ? 0u : in->length;
    s.first = in->steps_page < 0 ? 0u : (uint32_t)in->steps_page * PAGE_STEPS;
    s.count = s.first >= length               ? 0u
              : length - s.first < PAGE_STEPS ? length - s.first
                                              : PAGE_STEPS;
    if (in->position >= (int32_t)s.first && (uint32_t)in->position < s.first + s.count)
        s.playhead = in->position - (int32_t)s.first;
    return s;
}

static int plays(const uint8_t *mask, uint32_t step)
{
    return (mask[step >> 3] >> (step & 7u)) & 1u;
}

static void draw_step(const dk_canvas *canvas, uint32_t at, int played, int playhead)
{
    const int32_t x = GROUP_X + (int32_t)(at / STEPS_PER_GROUP) * GROUP_PITCH +
                      (int32_t)(at % STEPS_PER_GROUP) * (STEP_W + STEP_GAP);
    if (played)
        canvas->fill_rect(canvas, x, STEPS_Y, x + STEP_W - 1, STEPS_Y + STEP_H - 1, 1);
    else
        canvas->frame_rect(canvas, x, STEPS_Y, x + STEP_W - 1, STEPS_Y + STEP_H - 1, 1);
    if (playhead)
        canvas->fill_rect(canvas, x, PLAYHEAD_Y, x + STEP_W - 1, PLAYHEAD_Y, 1);
}

void mantra_steps_draw(const dk_canvas *canvas, const mantra_steps *steps, const uint8_t *mask)
{
    for (uint32_t at = 0; at < steps->count; ++at)
        draw_step(canvas, at, plays(mask, steps->first + at), (int32_t)at == steps->playhead);
}
