/* Host driver for the words of the header of LEARN (learn_steps.c): the state of the service and the time in, the header out. A failed check aborts. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/core/status.h>

#include "../src/c/learn_steps.h"

#define SECOND 1500u

static learn_steps steps;
static learn_header header;
static dk_midi_learn state;

static void shows(uint32_t at, int lights, const char *words, learn_icon icon, uint32_t step)
{
    assert(learn_steps_show(&steps, &state, at, lights, &header));
    assert(!strcmp(header.words, words) && header.icon == icon && header.step == step);
}

static void change(uint8_t stage, int32_t reason, uint8_t slot)
{
    state.stage = stage;
    state.reason = reason;
    state.slot = slot;
    state.serial++;
}

int main(void)
{
    learn_steps_reset(&steps);
    assert(!learn_steps_show(&steps, &state, 0, 1, &header));

    change(DK_MIDI_LEARN_KNOB, 0, DK_MIDI_NO_SLOT);
    shows(10, 1, "PRESS A KNOB", LEARN_ICON_PRESS, 1);
    /* a panel that blinks NO needs no words for it; one that does not says them after a moment */
    shows(10 + 9 * SECOND, 1, "PRESS A KNOB", LEARN_ICON_PRESS, 1);
    shows(10 + 3 * SECOND, 0, "NO: CANCEL", LEARN_ICON_NONE, 1);

    change(DK_MIDI_LEARN_CONTROL, 0, DK_MIDI_NO_SLOT);
    shows(20 * SECOND, 0, "MOVE A CONTROL", LEARN_ICON_MOVE, 2);
    shows(29 * SECOND, 0, "MOVE A CONTROL", LEARN_ICON_MOVE, 2);

    /* the saved control, then the next knob */
    state.mapping.number = 74;
    state.mapping.source = dk_midi_source(DK_MIDI_CC, 0);
    change(DK_MIDI_LEARN_KNOB, 0, 3);
    shows(30 * SECOND, 1, "CC 74 SAVED", LEARN_ICON_SAVED, 3);
    shows(32 * SECOND, 1, "PRESS A KNOB", LEARN_ICON_PRESS, 1);

    /* a refused press says why for a moment, and again for the next refusal */
    change(DK_MIDI_LEARN_KNOB, DK_E_UNMAPPABLE, DK_MIDI_NO_SLOT);
    shows(40 * SECOND, 1, "KNOB CANNOT BE MAPPED", LEARN_ICON_WARN, 0);
    shows(42 * SECOND, 1, "PRESS A KNOB", LEARN_ICON_PRESS, 1);
    change(DK_MIDI_LEARN_KNOB, DK_E_TABLE_FULL, DK_MIDI_NO_SLOT);
    shows(43 * SECOND, 1, "LIST FULL", LEARN_ICON_WARN, 0);

    change(DK_MIDI_LEARN_OFF, 0, DK_MIDI_NO_SLOT);
    assert(!learn_steps_show(&steps, &state, 44 * SECOND, 1, &header));
    return 0;
}
