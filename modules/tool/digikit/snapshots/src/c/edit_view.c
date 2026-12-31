/* edit_view: see edit_view.h. */
#include "edit_view.h"

#include <dk/core/status.h>
#include <dk/platform/shortcuts.h>
#include <dk/shared/keys.h>
#include <dk/shortcuts/gen/imports.h>

#include "edit.h"
#include "header_view.h"
#include "snapshot_words.h"
#include "yes_key.h"

/* a moment without input */
#define QUIET_TICKS (2000 / HEADER_TICK_MS)

static struct {
    const snapshots_calls *calls;
    edit edit;
    yes_key yes;
    uint32_t still; /* ticks since the last turn */
    int away;
} g;

static void note(const header_line *line)
{
    header_view_note(line);
}

static void warn(const char *words)
{
    header_line line;
    snapshot_words_warn(words, &line);
    note(&line);
}

/* The keys are the module's own again. */
static void leave(void)
{
    dk_shortcuts_mode_end();
}

static int source(header_line *out)
{
    if (!g.edit.slot)
        return 0;
    const uint8_t slot = g.edit.slot;
    const edit_seen seen = edit_watch(&g.edit, g.calls);
    if (seen == EDIT_SEEN_GONE) {
        leave();
        return 0;
    }
    g.away = seen == EDIT_SEEN_AWAY;
    if (seen == EDIT_SEEN_TURN)
        g.still = 0;
    else if (g.still < QUIET_TICKS)
        g.still++;
    if (seen == EDIT_SEEN_MAX) {
        header_line line;
        snapshot_words_max(slot, &line);
        note(&line);
    }
    if (seen == EDIT_SEEN_NO_ROOM)
        warn(snapshot_words_refusal(DK_E_SET_FULL));
    snapshot_words_edit(&g.edit, g.still >= QUIET_TICKS, g.away, out);
    return 1;
}

static void finish(int save)
{
    /* another pattern: the line says where to go */
    if (!g.edit.slot || g.away)
        return;
    const uint8_t slot = g.edit.slot;
    const int32_t r = save ? edit_save(&g.edit, g.calls) : edit_cancel(&g.edit, g.calls);
    if (r != 0) {
        warn(r == DK_E_SET_FULL ? "NOT SAVED: NO ROOM" : snapshot_words_refusal(r));
        return;
    }
    leave();
    if (save) {
        header_line line;
        snapshot_words_saved(slot, !g.edit.taken.count, &line);
        note(&line);
    }
}

static void yes_on(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    yes_key_press(&g.yes);
}

static void yes_off(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    if (yes_key_release(&g.yes))
        finish(1);
}

static void no_off(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    finish(0);
}

static const dk_mode_key keys[] = {
    {.size = sizeof(dk_mode_key), .key = DK_KEY_YES, .on = yes_on, .off = yes_off},
    {.size = sizeof(dk_mode_key), .key = DK_KEY_NO, .off = no_off},
};

void edit_view_init(const snapshots_calls *calls)
{
    g.calls = calls;
}

int32_t edit_view_begin(uint8_t slot)
{
    if (g.edit.slot)
        return DK_E_BUSY;
    int32_t r = dk_shortcuts_mode_begin(keys, sizeof keys / sizeof keys[0], 0);
    if (r != 0)
        return r;
    r = edit_begin(&g.edit, g.calls, slot);
    if (r != 0) {
        leave();
        return r;
    }
    g.yes = (yes_key){0, 0};
    g.still = 0;
    g.away = 0;
    header_view_follow(source);
    return 0;
}

int edit_view_on(void)
{
    return g.edit.slot != 0;
}

void edit_view_chord(void)
{
    yes_key_used(&g.yes);
}

void edit_view_fini(void)
{
    if (g.edit.slot)
        edit_drop(&g.edit, g.calls);
}
