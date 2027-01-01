/* subject: the module's pure parts, joined as edit_view.c, keys/slot_key_view.c and page_view.c join them on the device. */
#include <string.h>

#include <dk/core/status.h>
#include <dk/shared/keys.h>

#include "../../src/c/edit/edit_session.h"
#include "../../src/c/keys/slot_key.h"
#include "../../src/c/morph/morph.h"
#include "../../src/c/page/page_changes.h"
#include "../../src/c/page/snapshot_screens.h"
#include "../../src/c/snapshot/current_way_back.h"
#include "../../src/c/store/snapshot_store.h"
#include "subject.h"
#include "world.h"

static const snapshots_calls calls = {
    .get = world_get,
    .set = world_set,
    .kit = world_kit,
    .project = world_project_number,
    .load = world_load,
    .save = world_save,
    .remove = world_remove,
    .next = world_next,
    .device_first = world_device_first,
    .info = world_info,
    .sound_mark = world_sound_mark,
    .replaced = world_replaced,
    .replaced_take = world_replaced_take,
    .alloc = world_alloc,
    .free = world_free,
    .selected_track = world_selected,
    .turn_goes_to_step = world_step,
    .pattern = world_pattern,
};

static edit_session session;
static snapshot_screens screens;
static int keys;
static morph morphing;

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
    snapshot_screens_answered(&screens, &calls, answer);
    return 0;
}

static const edit_session_ports session_ports = {keys_take, keys_give, note};
static const slot_key_ports key_ports = {show_on_page, note};

void subject_load(void)
{
    memset(&session, 0, sizeof session);
    memset(&screens, 0, sizeof screens);
    memset(&morphing, 0, sizeof morphing);
    snapshot_screens_init(&screens, &morphing);
    keys = 0;
    edit_session_init(&session, &calls, &session_ports);
}

void subject_unload(void)
{
    if (!session.calls)
        return;
    edit_session_drop(&session);
}

static subject_answer said(subject_said what, int32_t status)
{
    return (subject_answer){what, status};
}

subject_answer subject_press(uint8_t slot)
{
    snapshots_answer a;
    if (!slot_key(&session, &key_ports, slot, &a))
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
    const int32_t r = edit_session_begin(&session, slot);
    return said(r ? SUBJECT_REFUSED : SUBJECT_DONE, r);
}

static subject_answer finished(int32_t r)
{
    return said(r == 0            ? SUBJECT_DONE
                : r == 1          ? SUBJECT_NOTHING
                : r == EDIT_SAVED ? SUBJECT_STILL_ON
                                  : SUBJECT_REFUSED,
                r);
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

/* One event of a key on the module's view. */
static void key_event(uint32_t key, uint32_t flags)
{
    const dk_input_event e = {DK_INPUT_KEY, key, flags, 0, 0};
    snapshot_screens_key(&screens, &calls, 0, &e);
}

static void tap(uint32_t key, uint32_t flags)
{
    key_event(key, DK_INPUT_FLAG_DOWN | flags);
    key_event(key, flags);
}

subject_answer subject_put_back(void)
{
    if (edit_session_on(&session) || !subject_broke())
        return said(SUBJECT_NOTHING, 0);
    screens.page.said[0] = 0;
    snapshot_page_put_back(&screens.page, &calls);
    return said(screens.page.said[0] ? SUBJECT_REFUSED : SUBJECT_DONE, 0);
}

void subject_open(void)
{
    if (edit_session_on(&session))
        return;
    snapshot_screens_open(&screens, &calls);
}

subject_answer subject_remove(uint8_t slot, uint32_t item, uint32_t track)
{
    static knob_list list;
    if (edit_session_on(&session))
        return said(SUBJECT_NOTHING, 0);
    const int32_t r = snapshot_store_load(&calls, slot, &list);
    if (r != 0)
        return said(SUBJECT_REFUSED, r);
    if (knob_list_find(&list, world_id(item), (uint8_t)track) < 0)
        return said(SUBJECT_NOTHING, 0);
    snapshot_screens_open(&screens, &calls);
    tap(DK_KEY_TRIG(slot), 0);
    /* with the offer of a put back, YES takes that: the opened snapshot is reached without it */
    if (screens.page.broke)
        opened_snapshot_open(&screens.opened, &calls, 0, slot);
    else
        tap(DK_KEY_YES, 0);
    opened_snapshot *opened = &screens.opened;
    const int row = knob_rows_row(&opened->rows,
                                  knob_list_find(&opened->knobs, world_id(item), (uint8_t)track));
    const dk_browser_view rows = opened_snapshot_browser(opened);
    dk_focus_list_select(&opened->focus, opened->list, &rows, (uint32_t)row);
    tap(DK_KEY_RIGHT, 0);
    tap(DK_KEY_YES, 0);
    if (strstr(opened->said, "STILL ON"))
        return said(SUBJECT_STILL_ON, 0);
    return said(opened->said[0] ? SUBJECT_REFUSED : SUBJECT_DONE, 0);
}

/* FUNC + `key` on the page with the cursor on `slot`: the line says what it did, or why not. */
static subject_answer change(uint8_t slot, uint32_t key, const char *did)
{
    if (edit_session_on(&session))
        return said(SUBJECT_NOTHING, 0);
    snapshot_screens_open(&screens, &calls);
    tap(DK_KEY_TRIG(slot), 0);
    tap(key, DK_INPUT_FLAG_FUNC);
    const char *line = screens.page.said;
    if (!line[0] || !strcmp(line, "NOTHING TO PASTE"))
        return said(SUBJECT_NOTHING, 0);
    if (strstr(line, "STILL ON"))
        return said(SUBJECT_STILL_ON, 0);
    return said(strncmp(line, did, strlen(did)) ? SUBJECT_REFUSED : SUBJECT_DONE, 0);
}

subject_answer subject_copy(uint8_t slot)
{
    return change(slot, DK_KEY_RECORD, "COPY");
}

subject_answer subject_paste(uint8_t slot)
{
    return change(slot, DK_KEY_STOP, "PASTE");
}

subject_answer subject_clear(uint8_t slot)
{
    return change(slot, DK_KEY_PLAY, "CLEAR");
}

void subject_pass(void)
{
    header_line line;
    slot_key_tick(&session);
    edit_session_pass(&session, &line);
    morph_pass(&morphing, &calls, edit_session_on(&session));
}

subject_answer subject_set_end(int is_b, uint8_t slot)
{
    if (edit_session_on(&session))
        return said(SUBJECT_NOTHING, 0);
    const int32_t r = morph_set_end(&calls, is_b, slot);
    return said(r ? SUBJECT_REFUSED : SUBJECT_DONE, r);
}

subject_answer subject_morph(int32_t position)
{
    if (edit_session_on(&session))
        return said(SUBJECT_NOTHING, 0);
    morph_pass(&morphing, &calls, 0); /* the project's position */
    morphing.value = position;
    if (position == morphing.applied)
        return said(SUBJECT_NOTHING, 0);
    morph_pass(&morphing, &calls, 0);
    const int32_t r = morphing.status;
    if (r == DK_E_BUSY) /* the model drops the try that a later pass would make */
        morphing.value = morphing.applied;
    return r == 0                                   ? said(SUBJECT_DONE, 0)
           : r == DK_E_STATE || r == DK_E_SET_NOKEY ? said(SUBJECT_NOTHING, 0)
                                                    : said(SUBJECT_REFUSED, r);
}

subject_answer subject_morph_off(void)
{
    const int on = !edit_session_on(&session) && subject_on() == WAY_BACK_MORPH;
    const int32_t r = on ? morph_off(&calls) : 0;
    return said(r ? SUBJECT_REFUSED : on ? SUBJECT_DONE : SUBJECT_NOTHING, r);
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
    const int busy = w.busy_store, bad = w.bad_store;
    w.busy_store = w.bad_store = 0;
    snapshots_look(&calls, on, broke);
    w.busy_store = busy;
    w.bad_store = bad;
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

int subject_snapshot_value(uint8_t slot, uint32_t item, uint32_t track, int16_t *value)
{
    static knob_list list;
    const int busy = w.busy_store;
    w.busy_store = 0;
    snapshot_store_load(&calls, slot, &list);
    w.busy_store = busy;
    const int at = knob_list_find(&list, world_id(item), (uint8_t)track);
    if (at < 0)
        return 0;
    *value = list.knobs[at].target;
    return 1;
}

/* The saved way back of `kit`, read past the faults of the store. */
static const way_back *saved_way_back(uint32_t kit)
{
    static way_back back;
    const int busy = w.busy_store, bad = w.bad_store;
    w.busy_store = w.bad_store = 0;
    snapshot_store_way_back(&calls, kit, &back);
    w.busy_store = busy;
    w.bad_store = bad;
    return &back;
}

int subject_way_back_keeps(uint32_t kit, uint32_t tracks)
{
    const way_back *back = saved_way_back(kit);
    for (int i = 0; i < back->knobs.count; i++)
        if (!((tracks >> back->knobs.knobs[i].track) & 1u))
            return 1;
    return 0;
}

int subject_way_back_holds(uint32_t kit, uint32_t track, uint32_t item)
{
    return knob_list_find(&saved_way_back(kit)->knobs, world_id(item), (uint8_t)track) >= 0;
}

void subject_see_replaced(void)
{
    static way_back back;
    current_way_back_read(&calls, world_kit(), &back);
}

void subject_store(uint8_t slot, const uint8_t (*knobs)[2], int count, int16_t value)
{
    static knob_list list;
    knob_list_clear(&list);
    for (int i = 0; i < count; i++) {
        const knob k = {world_id(knobs[i][1]), knobs[i][0], value, 0, 0};
        knob_list_put(&list, &k, KNOB_LIST_MAX);
    }
    if (count)
        snapshot_store_keep(&calls, slot, &list);
}
