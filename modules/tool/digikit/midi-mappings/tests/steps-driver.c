/* Host driver for the words of the header of LEARN (learn_steps.c): the state of the service and the time in, the header out. A failed check aborts. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/core/status.h>
#include <dk/design/screen_icons.h>

#include "../src/c/learn_steps.h"

#define SECOND 1500u

static learn_steps steps;
static learn_screen header;
static dk_midi_learn state;

/* the names of the groups ask for it: no setting here */
int32_t dk_param_info(dk_param_id p, dk_param_info_t *out)
{
    (void)p;
    (void)out;
    return -1;
}
uint32_t dk_device_track_count(void)
{
    return 16;
}
static int32_t track;
static const char *action = "";

static void shows(uint32_t at, int lights, const char *words, const dk_glyph *icon, uint32_t step)
{
    assert(learn_steps_show(&steps, &state, at, track, lights, action, &header) ==
           LEARN_SHOWS_HEADER);
    assert(!strcmp(header.words, words) &&
           (icon ? header.icon && header.icon->w == icon->w &&
                       !memcmp(header.icon->frames, icon->frames, 9 * sizeof(uint32_t))
                 : !header.icon) &&
           header.step == step);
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
    assert(learn_steps_show(&steps, &state, 0, 0, 1, "", &header) == LEARN_SHOWS_NOTHING);

    change(DK_MIDI_LEARN_KNOB, 0, DK_MIDI_NO_SLOT);
    shows(10, 1, "PRESS A KNOB", &dk_screen_icon_press, 1);
    /* a panel that blinks NO needs no words for it; one that does not says them after a moment */
    shows(10 + 9 * SECOND, 1, "PRESS A KNOB", &dk_screen_icon_press, 1);
    shows(10 + 3 * SECOND, 0, "NO: CANCEL", 0, 1);

    change(DK_MIDI_LEARN_CONTROL, 0, DK_MIDI_NO_SLOT);
    shows(20 * SECOND, 0, "MOVE A CONTROL", &dk_screen_icon_move, 2);
    shows(29 * SECOND, 0, "MOVE A CONTROL", &dk_screen_icon_move, 2);

    /* the saved control, then the next knob */
    state.mapping.number = 74;
    state.mapping.source = dk_midi_source(DK_MIDI_CC, 0);
    change(DK_MIDI_LEARN_KNOB, 0, 3);
    shows(30 * SECOND, 1, "CC 74 SAVED", &dk_screen_icon_tick, 3);
    shows(32 * SECOND, 1, "PRESS A KNOB", &dk_screen_icon_press, 1);

    /* a refused press says why for a moment, and again for the next refusal */
    change(DK_MIDI_LEARN_KNOB, DK_E_UNMAPPABLE, DK_MIDI_NO_SLOT);
    shows(40 * SECOND, 1, "KNOB CANNOT BE MAPPED", &dk_screen_icon_warn, 0);
    shows(42 * SECOND, 1, "PRESS A KNOB", &dk_screen_icon_press, 1);
    change(DK_MIDI_LEARN_KNOB, DK_E_TABLE_FULL, DK_MIDI_NO_SLOT);
    shows(43 * SECOND, 1, "LIST FULL", &dk_screen_icon_warn, 0);

    /* another track: the header of the firmware shows for a second */
    change(DK_MIDI_LEARN_KNOB, 0, DK_MIDI_NO_SLOT);
    shows(50 * SECOND, 1, "PRESS A KNOB", &dk_screen_icon_press, 1);
    track = 3;
    assert(learn_steps_show(&steps, &state, 51 * SECOND, track, 1, "", &header) ==
           LEARN_SHOWS_PAGE);
    assert(learn_steps_show(&steps, &state, 52 * SECOND - 1, track, 1, "", &header) ==
           LEARN_SHOWS_PAGE);
    shows(52 * SECOND, 1, "PRESS A KNOB", &dk_screen_icon_press, 1);
    /* a press during that second shows its step at once */
    track = 4;
    assert(learn_steps_show(&steps, &state, 53 * SECOND, track, 1, "", &header) ==
           LEARN_SHOWS_PAGE);
    change(DK_MIDI_LEARN_CONTROL, 0, DK_MIDI_NO_SLOT);
    shows(53 * SECOND + 1, 1, "MOVE A CONTROL", &dk_screen_icon_move, 2);

    /* another page shows its header too; a menu over the page, which has no mark, does not */
    change(DK_MIDI_LEARN_KNOB, 0, DK_MIDI_NO_SLOT);
    state.page = 3;
    shows(55 * SECOND, 1, "PRESS A KNOB", &dk_screen_icon_press, 1);
    state.page = 0;
    shows(56 * SECOND, 1, "PRESS A KNOB", &dk_screen_icon_press, 1);
    state.page = 3;
    shows(57 * SECOND, 1, "PRESS A KNOB", &dk_screen_icon_press, 1);
    state.page = 4;
    assert(learn_steps_show(&steps, &state, 58 * SECOND, track, 1, "", &header) ==
           LEARN_SHOWS_PAGE);
    shows(59 * SECOND, 1, "PRESS A KNOB", &dk_screen_icon_press, 1);

    /* a project that went away: the save is refused and LEARN waits for the next knob */
    change(DK_MIDI_LEARN_KNOB, DK_E_SET_NO_PROJECT, DK_MIDI_NO_SLOT);
    shows(60 * SECOND, 1, "NO PROJECT", &dk_screen_icon_warn, 0);
    shows(62 * SECOND, 1, "PRESS A KNOB", &dk_screen_icon_press, 1);

    /* LEARN for an action names it for a second, then asks for its control */
    action = "NEXT MANTRA";
    state.mapping.target = dk_midi_target(DK_MIDI_ACTION, 0);
    change(DK_MIDI_LEARN_CONTROL, 0, DK_MIDI_NO_SLOT);
    shows(70 * SECOND, 1, "NEXT MANTRA", 0, 2);
    shows(71 * SECOND, 1, "SEND A NOTE OR CC", &dk_screen_icon_move, 2);
    state.mapping.number = 60;
    state.mapping.source = dk_midi_source(DK_MIDI_NOTE, 0);
    change(DK_MIDI_LEARN_KNOB, 0, 3);
    shows(72 * SECOND, 1, "NOTE C5 SAVED", &dk_screen_icon_tick, 3);

    change(DK_MIDI_LEARN_OFF, 0, DK_MIDI_NO_SLOT);
    assert(learn_steps_show(&steps, &state, 64 * SECOND, track, 1, "", &header) ==
           LEARN_SHOWS_NOTHING);
    return 0;
}
