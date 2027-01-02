/* The fake service (fake.h): the facts the real one gives for a list, a save, a delete, LEARN and the names of a knob. */
#include <string.h>

#include <dk/core/status.h>
#include <dk/core/text.h>
#include <dk/platform/parameters.h>

#include "fake.h"

uint32_t dk_device_track_count(void)
{
    return MIDI_FAKE_TRACKS;
}

midi_fake_service midi_fake;

/* what a knob is part of, and its short name, as dk_midi_names gives them */
static const struct {
    const char *owner, *name;
} knob_names[FAKE_STOCK_KNOBS] = {
    [FAKE_CUTOFF] = {"", "Cutoff"},        [FAKE_DECAY] = {"", "Decay"},
    [FAKE_LONG] = {"", "Grain Spray Amt"}, [FAKE_START] = {"", "Shot Start"},
    [FAKE_PAN] = {"Filter", "Pan"},        [FAKE_ENV] = {"Filter", "Env"},
    [FAKE_TIME] = {"Delay", "Time"},
};

uint32_t dk_midi_revision(void)
{
    return midi_fake.revision;
}

int32_t dk_midi_list(uint32_t first, void *out, uint32_t max)
{
    dk_midi_row *rows = out;
    uint32_t n = 0;
    midi_fake.lists++;
    if (midi_fake.refuse)
        return midi_fake.refuse;
    for (uint32_t slot = first; slot < MAPPING_SLOTS && n < max; slot++)
        if (midi_fake.used[slot])
            rows[n++] = midi_fake.row[slot];
    return (int32_t)n;
}

/* The fake has no rule of its own: a test says with `refuse` what the service answers. It keeps what a write named. */
int32_t dk_midi_delete(const dk_midi_row *seen)
{
    midi_fake.deletes++;
    midi_fake.seen = *seen;
    if (midi_fake.refuse)
        return midi_fake.refuse;
    midi_fake_remove(midi_fake.seen.slot);
    return 0;
}

int32_t dk_midi_change(const dk_midi_row *seen, const dk_midi_mapping *mapping)
{
    midi_fake.saves++;
    midi_fake.saved = *mapping;
    midi_fake.seen = *seen;
    if (midi_fake.refuse)
        return midi_fake.refuse;
    midi_fake.row[seen->slot].mapping = midi_fake.saved;
    midi_fake.revision++;
    return seen->slot;
}

int32_t dk_midi_learn_start(void)
{
    midi_fake.starts++;
    if (midi_fake.refuse)
        return midi_fake.refuse;
    if (midi_fake.learn.stage == DK_MIDI_LEARN_OFF) {
        midi_fake.learn.stage = DK_MIDI_LEARN_KNOB;
        midi_fake.learn.slot = DK_MIDI_NO_SLOT;
        midi_fake.learn.serial++;
    }
    return 0;
}

int32_t dk_midi_learn_stop(void)
{
    midi_fake.stops++;
    midi_fake.learn.stage = DK_MIDI_LEARN_OFF;
    return 0;
}

int32_t dk_midi_learn_state(void *out)
{
    memcpy(out, &midi_fake.learn, sizeof midi_fake.learn);
    return 0;
}

int32_t dk_midi_learn_show(void *out)
{
    return dk_midi_learn_state(out);
}

int32_t dk_midi_learn_action(const void *action)
{
    midi_fake.learned = *(const dk_param_id *)action;
    const int32_t status = dk_midi_learn_start();
    if (status == 0) {
        midi_fake.learn.stage = DK_MIDI_LEARN_CONTROL;
        midi_fake.learn.mapping.target = dk_midi_target(DK_MIDI_ACTION, 0);
        midi_fake.learn.mapping.param = midi_fake.learned;
        midi_fake.learn.serial++;
    }
    return status;
}

int32_t dk_midi_actions(uint32_t first, void *out, uint32_t max)
{
    uint32_t n = 0;
    for (uint32_t i = first; i < midi_fake.actions && n < max; i++)
        ((dk_midi_action *)out)[n++] = midi_fake.action[i];
    return (int32_t)n;
}

void midi_fake_action(uint32_t module, const char *module_name, uint32_t action, const char *label)
{
    dk_midi_action *e = &midi_fake.action[midi_fake.actions++];
    memset(e, 0, sizeof *e);
    e->id = (dk_param_id){module, action};
    dk_text_copy(e->label, sizeof e->label, label);
    dk_text_copy(e->module_name, sizeof e->module_name, module_name);
    midi_fake.revision++;
}

int32_t dk_midi_names(const void *mapping, void *out)
{
    const dk_midi_mapping *m = mapping;
    dk_midi_knob_names *names = out;
    if (dk_midi_target_kind(m) != DK_MIDI_STOCK)
        return DK_E_CONTRACT;
    if (m->code >= FAKE_STOCK_KNOBS)
        return DK_E_UNMAPPABLE;
    names->name = knob_names[m->code].name;
    names->owner = knob_names[m->code].owner;
    names->short_name = knob_names[m->code].name;
    return 0;
}

int32_t dk_param_info(dk_param_id p, dk_param_info_t *out)
{
    if (!midi_fake.loaded || p.module != 7)
        return DK_E_NOT_FOUND;
    memset(out, 0, sizeof *out);
    dk_text_copy(out->label, sizeof out->label, "PLUCK DECAY");
    return 0;
}

static uint32_t midi_fake_blocks(void)
{
    return midi_fake.blocks;
}

static int32_t midi_fake_learn_action(dk_param_id id, const char *label)
{
    (void)label;
    return dk_midi_learn_action(&id);
}

const mapping_page_effects midi_fake_effects = {
    .source = {.revision = dk_midi_revision, .list = dk_midi_list},
    .remove = dk_midi_delete,
    .learn = dk_midi_learn_start,
    .actions = {.revision = dk_midi_revision, .list = dk_midi_actions},
    .learn_action = midi_fake_learn_action,
    .blocks = midi_fake_blocks,
};

void midi_fake_remove(uint32_t slot)
{
    midi_fake.revision += midi_fake.used[slot];
    midi_fake.used[slot] = 0;
}

void midi_fake_empty(void)
{
    memset(&midi_fake, 0, sizeof midi_fake);
    midi_fake.revision = 1;
    midi_fake.loaded = 1;
}

static dk_midi_row *take_row(uint32_t slot, uint32_t cc, uint32_t channel, uint32_t kind,
                             uint32_t track)
{
    dk_midi_row *row = &midi_fake.row[slot];
    memset(row, 0, sizeof *row);
    midi_fake.used[slot] = 1;
    midi_fake.revision++;
    row->slot = (uint8_t)slot;
    row->state = DK_MIDI_WORKS;
    row->mapping.number = (uint16_t)cc;
    row->mapping.source = dk_midi_source(DK_MIDI_CC, channel);
    row->mapping.target = dk_midi_target(kind, track);
    row->mapping.to = 127;
    return row;
}

void midi_fake_stock(uint32_t slot, uint32_t knob, uint32_t cc, uint32_t channel, uint32_t track)
{
    take_row(slot, cc, channel, DK_MIDI_STOCK, track)->mapping.code = (uint16_t)knob;
}

void midi_fake_module_knob(uint32_t slot, uint32_t cc, uint32_t track)
{
    dk_midi_row *row = take_row(slot, cc, 0, DK_MIDI_MODULE, track);
    row->mapping.param.module = 7;
    row->mapping.param.item = 1;
    if (!midi_fake.loaded)
        row->state = DK_MIDI_ABSENT;
}

void midi_fake_unusable(uint32_t slot)
{
    take_row(slot, 0, 0, 0, 0)->state = DK_MIDI_UNKNOWN;
}

void midi_fake_action_mapping(uint32_t slot, uint32_t kind, uint32_t number, uint32_t module,
                              uint32_t action)
{
    dk_midi_row *row = take_row(slot, number, 0, DK_MIDI_ACTION, 0);
    row->mapping.source = dk_midi_source(kind, 0);
    row->mapping.param.module = module;
    row->mapping.param.item = action;
}

void midi_fake_sample_actions(void)
{
    /* the names as a module writes them: the screens show them in capitals */
    midi_fake_action(100, "Mantra player", 1, "Next mantra");
    midi_fake_action(100, "Mantra player", 2, "Random mantra");
    midi_fake_action(200, "Track manager", 1, "Next track");
    midi_fake_action_mapping(8, DK_MIDI_NOTE, 60, 100, 2);
}

void midi_fake_sample(void)
{
    midi_fake_empty();
    midi_fake_stock(0, FAKE_CUTOFF, 74, 0, 0);
    midi_fake_stock(1, FAKE_DECAY, 75, 0, 0);
    midi_fake_stock(2, FAKE_LONG, 127, 15, 0);
    midi_fake_stock(3, FAKE_START, 20, 1, 0);
    midi_fake.loaded = 0;
    midi_fake_module_knob(4, 21, 1);
    midi_fake.loaded = 1;
    midi_fake.row[4].state = DK_MIDI_ABSENT;
    midi_fake_stock(5, FAKE_PAN, 10, 0, 1);
    midi_fake_stock(6, FAKE_ENV, 11, 0, 1);
    midi_fake_stock(7, FAKE_TIME, 82, 0, MIDI_FAKE_TRACKS);
}
