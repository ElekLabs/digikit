/* Host driver for the texts, the reasons, the list and its rows over the fake service (fake.h). A failed check aborts. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/core/status.h>

#include "../src/c/mapping_refusal.h"
#include "../src/c/mapping_rows.h"
#include "fake.h"

static action_list actions;
static mapping_list list;
static mapping_rows rows;

static void is(const char *got, const char *want)
{
    assert(got && !strcmp(got, want));
}

static dk_detail_list_item item(uint32_t row)
{
    dk_detail_list_item it = {0};
    const dk_detail_list_view view = mapping_rows_view(&rows, 0);
    view.item(view.arg, row, &it);
    return it;
}

/* the actions: their mappings after the tracks, under the module's name, named by the action */
static void action_mappings(void)
{
    midi_fake_empty();
    midi_fake_sample_actions();
    midi_fake_stock(3, FAKE_CUTOFF, 74, 0, 0);
    midi_fake_action_mapping(9, DK_MIDI_NRPN, 1 << 7 | 20, 200, 1);
    midi_fake_action_mapping(10, DK_MIDI_CC, 80, 300, 1);
    action_list_open(&actions, &midi_fake_effects.actions);
    mapping_list_open(&list, &midi_fake_effects.source, &actions);
    mapping_rows_of(&rows, &list, MAPPING_ALL_GROUPS);
    is(item(1).name, "MANTRA PLAYER");
    is(item(2).name, "RANDOM MANTRA");
    is(item(2).value, "NOTE C5");
    is(item(3).name, "TRACK MANAGER");
    is(item(4).name, "NEXT TRACK");
    is(item(4).value, "NRPN 1:20");
    /* a module that is not loaded */
    is(item(5).name, "NOT LOADED");
    is(item(6).name, "UNKNOWN ACTION");
    is(item(6).value, "CC 80");
}

int main(void)
{
    action_list_open(&actions, &midi_fake_effects.actions);
    /* the list: by track, FX after the tracks, unusable records last, by slot in a track, a heading before each next group */
    midi_fake_empty();
    midi_fake_unusable(0);
    midi_fake_stock(1, FAKE_TIME, 82, 0, MIDI_FAKE_TRACKS);
    midi_fake_stock(2, FAKE_PAN, 10, 3, 1);
    midi_fake_stock(3, FAKE_CUTOFF, 74, 0, 0);
    action_list_open(&actions, &midi_fake_effects.actions);
    mapping_list_open(&list, &midi_fake_effects.source, &actions);
    mapping_rows_of(&rows, &list, MAPPING_ALL_GROUPS);
    assert(mapping_rows_count(&rows) == 7);
    assert(mapping_rows_at(&rows, 0)->slot == 3 && !mapping_rows_at(&rows, 1));
    assert(mapping_rows_at(&rows, 2)->slot == 2 && mapping_rows_at(&rows, 4)->slot == 1);
    assert(mapping_rows_at(&rows, 6)->slot == 0 && mapping_rows_of_slot(&rows, 1) == 4);
    is(item(1).name, "TRACK 2");
    assert(item(1).header);
    is(item(2).name, "FILTER PAN");
    is(item(2).value, "CC 10");
    is(item(2).right, "CHAN 4");
    assert(!item(2).state);
    is(item(3).name, "FX");
    is(item(6).name, "UNKNOWN");
    is(item(6).state, "CANNOT BE USED");
    assert(!item(6).value && !item(6).right);
    dk_detail_list_view view = mapping_rows_view(&rows, 4);
    is(view.group, "FX");
    assert(view.item_count == 4 && view.item_position == 2 && !view.narrowed);

    /* one group: its rows only */
    mapping_rows_of(&rows, &list, 1);
    view = mapping_rows_view(&rows, 0);
    assert(view.count == 1 && view.item_count == 1 && view.narrowed);
    is(view.group, "TRACK 2");
    uint32_t groups[MAPPING_GROUPS];
    assert(mapping_list_groups(&list, groups) == 4 && groups[2] == MIDI_FAKE_TRACKS &&
           groups[3] == MAPPING_GROUP_UNKNOWN);

    /* the list is read again when the service says so and not before */
    const int reads = midi_fake.lists;
    assert(!mapping_list_poll(&list) && midi_fake.lists == reads);
    midi_fake_stock(4, FAKE_DECAY, 75, 0, 0);
    assert(mapping_list_poll(&list) && list.count == 5);
    /* a read that fails keeps the rows, says why and is not tried again */
    midi_fake.refuse = DK_E_BUSY;
    midi_fake.revision++;
    assert(mapping_list_poll(&list) && list.count == 5 && list.failed == MAPPING_REFUSAL_BUSY);
    assert(!mapping_list_poll(&list) && midi_fake.lists == reads + 2);
    midi_fake.refuse = 0;
    midi_fake.revision++;
    assert(mapping_list_poll(&list) && !list.failed);

    /* a first read that fails: no rows, the reason, one try until the revision changes or the screen opens again */
    midi_fake.refuse = DK_E_RUNTIME;
    const int before = midi_fake.lists;
    action_list_open(&actions, &midi_fake_effects.actions);
    mapping_list_open(&list, &midi_fake_effects.source, &actions);
    assert(!list.count && list.failed == MAPPING_REFUSAL_UPDATE_DIGIKIT);
    assert(!mapping_list_poll(&list) && midi_fake.lists == before + 1);
    midi_fake.refuse = 0;
    action_list_open(&actions, &midi_fake_effects.actions);
    mapping_list_open(&list, &midi_fake_effects.source, &actions);
    assert(list.count == 5 && !list.failed);

    /* states: a knob of a module that is gone, and a knob whose track has another machine */
    mapping_info info;
    midi_fake_empty();
    midi_fake.loaded = 0;
    midi_fake_module_knob(0, 21, 0);
    mapping_info_read(&midi_fake.row[0], &actions, &info);
    is(info.name, "UNKNOWN KNOB");
    assert(info.state == MAPPING_NOT_LOADED);
    midi_fake.loaded = 1;
    mapping_info_read(&midi_fake.row[0], &actions, &info);
    is(info.name, "PLUCK DECAY");
    assert(info.state == MAPPING_OTHER_MACHINE);
    midi_fake_stock(1, FAKE_CUTOFF, 74, 0, 0);
    midi_fake.row[1].state = DK_MIDI_ABSENT;
    mapping_info_read(&midi_fake.row[1], &actions, &info);
    is(info.name, "CUTOFF");
    assert(info.state == MAPPING_OTHER_MACHINE);

    /* a knob of the firmware reads as what it is part of and its short name */
    midi_fake_stock(2, FAKE_PAN, 10, 0, 0);
    mapping_info_read(&midi_fake.row[2], &actions, &info);
    is(info.name, "FILTER PAN");

    /* reasons */
    assert(mapping_refusal_of(0) == MAPPING_REFUSAL_NONE &&
           mapping_refusal_of(3) == MAPPING_REFUSAL_NONE);
    is(mapping_refusal_text(mapping_refusal_of(DK_E_UNMAPPABLE)), "KNOB CANNOT BE MAPPED");
    is(mapping_refusal_text(mapping_refusal_of(DK_E_TABLE_FULL)), "LIST FULL");
    is(mapping_refusal_text(mapping_refusal_of(DK_E_CONTRACT)), "CANNOT MAP CONTROL");
    is(mapping_refusal_text(mapping_refusal_of(-9999)), "NOT SAVED");
    action_mappings();
    return 0;
}
