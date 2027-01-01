/* morph_page: see morph_page.h. */
#include "morph_page.h"

#include <dk/core/status.h>
#include <dk/core/text.h>
#include <dk/shared/keys.h>

#include "../line/snapshot_words.h"
#include "../snapshot/work.h"
#include "morph_blend.h"

static uint8_t knobs_of(const snapshots_calls *calls, uint8_t slot)
{
    if (!slot || snapshot_store_load(calls, slot, &work.snapshot) != 0)
        return 0;
    return work.snapshot.count;
}

void morph_page_load(morph_page *page, const snapshots_calls *calls)
{
    snapshot_ends ends;
    uint8_t on, broke;
    const int32_t r = snapshot_store_ends(calls, &ends);
    page->a = ends.a;
    page->b = ends.b;
    page->knobs_a = knobs_of(calls, ends.a);
    page->knobs_b = knobs_of(calls, ends.b);
    const int32_t looked = snapshots_look(calls, &on, &broke);
    page->on = on == WAY_BACK_MORPH;
    if (r != 0 || looked != 0)
        page->refused = r != 0 ? r : looked;
}

void morph_page_open(morph_page *page, const snapshots_calls *calls, const morph *knob)
{
    *page = (morph_page){.open = 1, .knob = knob};
    morph_page_load(page, calls);
}

static void turn(morph *knob, int32_t by)
{
    const int32_t at = knob->value + by * MORPH_STEP;
    knob->value = at < 0 ? 0 : at > MORPH_END ? MORPH_END : at;
}

morph_page_answer morph_page_key(morph_page *page, const snapshots_calls *calls, morph *knob,
                                 const dk_input_event *e)
{
    if (e->kind == DK_INPUT_ENCODER) {
        page->refused = 0;
        if (page->a && page->b)
            turn(knob, e->delta);
        return MORPH_PAGE_TAKEN;
    }
    if (e->kind != DK_INPUT_KEY)
        return MORPH_PAGE_PASS;
    const uint32_t key = e->control;
    const int down = (e->flags & DK_INPUT_FLAG_DOWN) != 0;
    if (key == DK_KEY_YES) {
        if (down) {
            yes_key_press(&page->yes);
        } else if (yes_key_release(&page->yes)) {
            page->refused = morph_off(calls);
            morph_page_load(page, calls);
        }
        return MORPH_PAGE_TAKEN;
    }
    if (down && (key == DK_KEY_NO || key == DK_KEY_LEFT))
        return MORPH_PAGE_BACK;
    return MORPH_PAGE_PASS;
}

void morph_page_say(const morph_page *page, morph_page_words *out)
{
    const int32_t at = (page->knob->value + MORPH_STEP / 2) / MORPH_STEP;
    const int32_t why = page->refused ? page->refused : page->knob->status;
    out->position = page->on ? at : -1;
    if (!page->a || !page->b) {
        out->value = "SET A AND B";
        out->hint = "NO: BACK";
        return;
    }
    if (!page->on) {
        out->value = "OFF";
    } else if (at <= 0) {
        out->value = "A";
    } else if (at >= 127) {
        out->value = "B";
    } else {
        dk_text_utoa(out->number, (uint32_t)at);
        out->value = out->number;
    }
    if (why == DK_E_SET_NOKEY)
        out->hint = "A AND B ARE EMPTY";
    else if (why != 0 && why != DK_E_STATE)
        out->hint = snapshot_words_refusal(why);
    else
        out->hint = page->on ? "YES: OFF" : "TURN ANY KNOB";
}
