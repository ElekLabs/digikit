/* page_changes: see page_changes.h. */
#include "page_changes.h"

#include "../line/snapshot_words.h"
#include "../morph/morph.h"
#include "../snapshot/saved_place.h"
#include "../snapshot/work.h"

/* The page as it is after a change, with the words of what was done, or of why not. */
static void changed(snapshot_page *page, const snapshots_calls *calls, const char *did,
                    int32_t status)
{
    snapshot_page_load(page, calls);
    char words[SNAPSHOT_LINE_BYTES];
    snapshot_words_change(did, page->cursor, status, words, sizeof words);
    snapshot_page_say(page, words);
}

void snapshot_page_copy(snapshot_page *page, const snapshots_calls *calls)
{
    const int32_t r = snapshot_store_load(calls, page->cursor, &work.snapshot);
    if (r != 0 || snapshot_clipboard_copy(page->clipboard, &work.snapshot))
        changed(page, calls, "COPY", r);
}

void snapshot_page_paste(snapshot_page *page, const snapshots_calls *calls)
{
    if (!snapshot_clipboard_full(page->clipboard)) {
        snapshot_page_say(page, "NOTHING TO PASTE");
        return;
    }
    const int32_t r = saved_place_replace(calls, page->cursor, &page->seen[page->cursor - 1],
                                          &page->clipboard->knobs);
    changed(page, calls, "PASTE", r);
}

void snapshot_page_clear(snapshot_page *page, const snapshots_calls *calls)
{
    if (!((page->saved | page->broken) & (1u << (page->cursor - 1))))
        return;
    const int32_t r = saved_place_clear(calls, page->cursor, &page->seen[page->cursor - 1]);
    changed(page, calls, "CLEAR", r);
}

void snapshot_page_put_back(snapshot_page *page, const snapshots_calls *calls)
{
    const int32_t r = snapshots_off(calls);
    snapshot_page_load(page, calls);
    snapshot_page_say(page, r != 0 ? snapshot_words_refusal(r) : 0);
}

static void set_end(snapshot_page *page, const snapshots_calls *calls, int is_b)
{
    const int32_t r = morph_set_end(calls, is_b, page->cursor);
    snapshot_page_load(page, calls);
    if (r != 0)
        snapshot_page_say(page, snapshot_words_refusal(r));
}

void snapshot_page_set_a(snapshot_page *page, const snapshots_calls *calls)
{
    set_end(page, calls, 0);
}

void snapshot_page_set_b(snapshot_page *page, const snapshots_calls *calls)
{
    set_end(page, calls, 1);
}
