/* subject: the module's pure parts, joined as edit_view.c, keys/slot_key_view.c and page_view.c join them on the device. */
#include <string.h>

#include <dk/core/status.h>

#include "../../src/c/edit/edit_session.h"
#include "../../src/c/keys/slot_key.h"
#include "../../src/c/page/snapshot_page.h"
#include "../../src/c/store/snapshot_store.h"
#include "subject.h"
#include "world.h"

static const snapshots_calls calls = {
    .get = world_get,
    .set = world_set,
    .kit = world_kit,
    .load = world_load,
    .save = world_save,
    .remove = world_remove,
    .next = world_next,
    .device_first = world_device_first,
    .of_track = world_of_track,
    .alloc = world_alloc,
    .free = world_free,
    .selected_track = world_selected,
    .turn_goes_to_step = world_step,
    .pattern = world_pattern,
};

static edit_session session;
static watch seen;
static snapshot_page page;
static int keys;

static int32_t keys_take(void)
{
    keys = 1;
    return 0;
}

static void keys_give(void)
{
    keys = 0;
}

static void note(const header_line *line)
{
    (void)line;
}

static int show_on_page(const snapshots_answer *answer)
{
    snapshot_page_answered(&page, &calls, answer);
    return 0;
}

static const edit_session_ports session_ports = {keys_take, keys_give, note};
static const slot_key_ports key_ports = {show_on_page, note};

void subject_load(void)
{
    memset(&session, 0, sizeof session);
    memset(&seen, 0, sizeof seen);
    memset(&page, 0, sizeof page);
    keys = 0;
    edit_session_init(&session, &calls, &session_ports);
}

void subject_unload(void)
{
    if (!session.calls)
        return;
    edit_session_drop(&session);
    watch_drop(&seen, &calls);
}

static subject_answer said(subject_said what, int32_t status)
{
    return (subject_answer){what, status};
}

subject_answer subject_press(uint8_t slot)
{
    snapshots_answer a;
    if (!slot_key(&session, &seen, &key_ports, slot, &a))
        return said(SUBJECT_NOTHING, 0);
    if (a.said == SNAPSHOTS_REFUSED)
        return said(SUBJECT_REFUSED, a.status);
    return said(a.said == SNAPSHOTS_ON    ? SUBJECT_ON
                : a.said == SNAPSHOTS_OFF ? SUBJECT_OFF
                                          : SUBJECT_NOTHING,
                0);
}

subject_answer subject_edit(uint8_t slot)
{
    watch_catch_up(&seen, &calls);
    const int32_t r = edit_session_begin(&session, slot);
    return said(r ? SUBJECT_REFUSED : SUBJECT_DONE, r);
}

static subject_answer finished(int32_t r)
{
    return said(r == 0 ? SUBJECT_DONE : r == 1 ? SUBJECT_NOTHING : SUBJECT_REFUSED, r);
}

subject_answer subject_yes(void)
{
    edit_session_yes_down(&session);
    return finished(edit_session_yes_up(&session));
}

subject_answer subject_no(void)
{
    return finished(edit_session_no_up(&session));
}

subject_answer subject_put_back(void)
{
    if (edit_session_on(&session) || !subject_broke())
        return said(SUBJECT_NOTHING, 0);
    watch_catch_up(&seen, &calls);
    page.said[0] = 0;
    snapshot_page_put_back(&page, &calls);
    return said(page.said[0] ? SUBJECT_REFUSED : SUBJECT_DONE, 0);
}

void subject_open(void)
{
    if (edit_session_on(&session))
        return;
    watch_catch_up(&seen, &calls);
    snapshot_page_open(&page, &calls);
}

void subject_pass(void)
{
    header_line line;
    if (edit_session_holds(&session, world_kit()))
        watch_drop(&seen, &calls);
    else
        watch_pass(&seen, &calls);
    edit_session_pass(&session, &line);
}

uint8_t subject_editing(void)
{
    return session.edit.slot;
}

int subject_keys_taken(void)
{
    return keys;
}

static void look(uint8_t *on, uint8_t *broke)
{
    const int busy = w.busy_store;
    w.busy_store = 0;
    snapshots_look(&calls, on, broke);
    w.busy_store = busy;
}

uint8_t subject_on(void)
{
    uint8_t on, broke;
    look(&on, &broke);
    return on;
}

uint8_t subject_broke(void)
{
    uint8_t on, broke;
    look(&on, &broke);
    return session.edit.slot ? 0 : broke;
}

int subject_snapshot_has(uint8_t slot, uint32_t item, uint32_t track, int32_t value)
{
    static knob_list list;
    const int busy = w.busy_store;
    w.busy_store = 0;
    snapshot_store_load(&calls, slot, &list);
    w.busy_store = busy;
    const int at = knob_list_find(&list, (dk_param_id){1, item}, (uint8_t)track);
    return at >= 0 && list.knobs[at].target == value;
}

void subject_store(uint8_t slot, const uint8_t (*knobs)[2], int count, int16_t value)
{
    static knob_list list;
    knob_list_clear(&list);
    for (int i = 0; i < count; i++) {
        const knob k = {{1, knobs[i][1]}, knobs[i][0], value, 0};
        knob_list_put(&list, &k);
    }
    if (count)
        snapshot_store_keep(&calls, slot, &list);
}
