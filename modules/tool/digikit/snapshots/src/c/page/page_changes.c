/* page_changes: see page_changes.h. */
#include "page_changes.h"

#include "../line/snapshot_words.h"
#include "../snapshot/saved_place.h"
#include "../snapshot/work.h"

/* The page as it is after a change, with the words of what was done, or of why not. */
static void changed(snapshot_page *page, const snapshots_calls *calls, const char *did,
                    int32_t status)
{
    snapshot_page_load(page, calls);
    char words[SNAPSHOT_LINE_BYTES];
    snapshot_words_change(did, page->cursor, words, sizeof words);
    snapshot_page_say(page, status != 0 ? snapshot_words_refusal(status) : words);
}

/* The place under the cursor as the page showed it. */
static saved_place_seen seen(const snapshot_page *page)
{
    const saved_place_seen was = {page->project, page->mark[page->cursor - 1]};
    return was;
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
    const saved_place_seen was = seen(page);
    const int32_t r = saved_place_replace(calls, page->cursor, &was, &page->clipboard->knobs);
    changed(page, calls, "PASTE", r);
}

void snapshot_page_clear(snapshot_page *page, const snapshots_calls *calls)
{
    if (!((page->saved | page->broken) & (1u << (page->cursor - 1))))
        return;
    const saved_place_seen was = seen(page);
    const int32_t r = saved_place_clear(calls, page->cursor, &was);
    changed(page, calls, "CLEAR", r);
}

void snapshot_page_put_back(snapshot_page *page, const snapshots_calls *calls)
{
    const int32_t r = snapshots_off(calls);
    snapshot_page_load(page, calls);
    snapshot_page_say(page, r != 0 ? snapshot_words_refusal(r) : 0);
}
