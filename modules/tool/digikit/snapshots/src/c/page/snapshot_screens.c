/* snapshot_screens: see snapshot_screens.h. */
#include "snapshot_screens.h"

#include <dk/core/status.h>

#include "../line/snapshot_words.h"
#include "../snapshot/saved_place.h"
#include "page_changes.h"

typedef void change_fn(snapshot_page *page, const snapshots_calls *calls);

/* What COPY, PASTE, CLEAR and the put back do, by the answer of the page. Tables: a chain over the answers becomes a jump table, which a module may not hold. */
static change_fn *const changes[] = {
    [SNAPSHOT_PAGE_COPY] = snapshot_page_copy,   [SNAPSHOT_PAGE_PASTE] = snapshot_page_paste,
    [SNAPSHOT_PAGE_CLEAR] = snapshot_page_clear, [SNAPSHOT_PAGE_PUT_BACK] = snapshot_page_put_back,
    [SNAPSHOT_PAGE_SET_A] = snapshot_page_set_a, [SNAPSHOT_PAGE_SET_B] = snapshot_page_set_b};

static const uint8_t asked_of[] = {[CLIP_COPY] = SNAPSHOT_PAGE_COPY,
                                   [CLIP_PASTE] = SNAPSHOT_PAGE_PASTE,
                                   [CLIP_CLEAR] = SNAPSHOT_PAGE_CLEAR};

static void load(snapshot_screens *screens, const snapshots_calls *calls)
{
    screens->kit = calls->kit();
    screens->project = calls->project();
    snapshot_page_load(&screens->page, calls);
    opened_snapshot_load(&screens->opened, calls);
}

void snapshot_screens_init(snapshot_screens *screens, morph *knob)
{
    screens->knob = knob;
    screens->morphing.open = 0;
    knob_list_clear(&screens->clipboard.knobs);
    screens->chords.held = 0;
    opened_snapshot_close(&screens->opened);
}

void snapshot_screens_open(snapshot_screens *screens, const snapshots_calls *calls)
{
    screens->chords.held = 0;
    screens->kit = calls->kit();
    screens->project = calls->project();
    opened_snapshot_close(&screens->opened);
    screens->morphing.open = 0;
    snapshot_page_open(&screens->page, calls, &screens->clipboard);
}

void snapshot_screens_close(snapshot_screens *screens)
{
    opened_snapshot_close(&screens->opened);
}

void snapshot_screens_follow(snapshot_screens *screens, const snapshots_calls *calls)
{
    int changed = calls->kit() != screens->kit || calls->project() != screens->project;
    uint32_t mark;
    if (screens->morphing.open)
        morph_page_load(&screens->morphing, calls);
    if (!changed && screens->opened.slot &&
        snapshot_store_mark(calls, screens->opened.slot, &mark) == 0)
        changed = mark != screens->opened.seen.mark;
    if (changed)
        load(screens, calls);
}

/* REMOVE of the knob that the menu was opened on, from the place as it was shown. */
static void remove_knob(snapshot_screens *screens, const snapshots_calls *calls)
{
    opened_snapshot *opened = &screens->opened;
    const int32_t r = saved_place_remove(calls, opened->slot, &opened->seen, &opened->target);
    load(screens, calls);
    if (r == 0)
        return;
    char words[SNAPSHOT_LINE_BYTES];
    snapshot_words_change("REMOVE", opened->slot, r, words, sizeof words);
    opened_snapshot_say(opened, words);
}

static screens_what opened_key(snapshot_screens *screens, const snapshots_calls *calls,
                               const dk_input_event *e)
{
    const opened_answer answer = opened_snapshot_key(&screens->opened, e);
    if (answer == OPENED_BACK) {
        opened_snapshot_close(&screens->opened);
        load(screens, calls);
    } else if (answer == OPENED_EDIT) {
        return SCREENS_EDIT;
    } else if (answer == OPENED_REMOVE) {
        remove_knob(screens, calls);
    }
    return answer == OPENED_PASS ? SCREENS_PASS : SCREENS_TAKEN;
}

static screens_what morph_key(snapshot_screens *screens, const snapshots_calls *calls,
                              const dk_input_event *e)
{
    const morph_page_answer answer = morph_page_key(&screens->morphing, calls, screens->knob, e);
    if (answer == MORPH_PAGE_BACK) {
        screens->morphing.open = 0;
        load(screens, calls);
    }
    return answer == MORPH_PAGE_PASS ? SCREENS_PASS : SCREENS_TAKEN;
}

/* What follows an answer of the page, from its keys or from a chord. */
static screens_what page_did(snapshot_screens *screens, const snapshots_calls *calls,
                             dk_ui_view *view, enum snapshot_page_answer answer)
{
    if (answer == SNAPSHOT_PAGE_CLOSE)
        return SCREENS_CLOSE;
    if (answer == SNAPSHOT_PAGE_EDIT)
        return SCREENS_EDIT;
    if (answer == SNAPSHOT_PAGE_MORPH)
        morph_page_open(&screens->morphing, calls, screens->knob);
    else if (answer == SNAPSHOT_PAGE_OPEN)
        opened_snapshot_open(&screens->opened, calls, view, screens->page.cursor);
    else if ((uint32_t)answer < sizeof changes / sizeof changes[0] && changes[answer])
        changes[answer](&screens->page, calls);
    return answer == SNAPSHOT_PAGE_PASS ? SCREENS_PASS : SCREENS_TAKEN;
}

screens_answer snapshot_screens_key(snapshot_screens *screens, const snapshots_calls *calls,
                                    dk_ui_view *view, const dk_input_event *e)
{
    screens_answer answer = {SCREENS_TAKEN, 0};
    clip_key asked;
    /* before the screens: no screen lets these through to the firmware */
    if (clip_keys_take(&screens->chords, e, &asked)) {
        /* an opened snapshot and MORPH have no copy, paste or clear */
        if (asked != CLIP_NONE && !screens->opened.slot && !screens->morphing.open) {
            snapshot_page_clip_keys(&screens->page);
            answer.what =
                page_did(screens, calls, view, (enum snapshot_page_answer)asked_of[asked]);
        }
        return answer;
    }
    if (screens->morphing.open) {
        answer.what = morph_key(screens, calls, e);
        return answer;
    }
    answer.slot = screens->opened.slot;
    if (answer.slot) {
        answer.what = opened_key(screens, calls, e);
        return answer;
    }
    const enum snapshot_page_answer did = snapshot_page_key(&screens->page, e);
    answer.what = page_did(screens, calls, view, did);
    answer.slot = screens->page.cursor;
    return answer;
}

void snapshot_screens_answered(snapshot_screens *screens, const snapshots_calls *calls,
                               const snapshots_answer *answer)
{
    snapshot_page_answered(&screens->page, calls, answer);
    if (screens->morphing.open)
        morph_page_load(&screens->morphing, calls);
    if (!screens->opened.slot)
        return;
    /* the list shows no on or off: the heading says what the key did */
    header_line line;
    snapshot_words_answer(answer, &line);
    opened_snapshot_set_by_trig(&screens->opened);
    opened_snapshot_load(&screens->opened, calls);
    opened_snapshot_say(&screens->opened, line.words);
}

int snapshot_screens_edit_refused(snapshot_screens *screens, int32_t status)
{
    if (screens->opened.slot && status == DK_E_SET_OFF) {
        opened_snapshot_say(&screens->opened, snapshot_words_refusal(status));
        return 1;
    }
    return snapshot_page_edit_refused(&screens->page, status);
}
