/* edit_session: see edit_session.h. */
#include "edit_session.h"

#include "../line/snapshot_words.h"

/* a moment without input */
#define QUIET_PASSES (2000 / HEADER_TICK_MS)

static void warn(const edit_session *s, const char *words)
{
    header_line line;
    snapshot_words_warn(words, &line);
    s->ports->note(&line);
}

void edit_session_init(edit_session *s, const snapshots_calls *calls,
                       const edit_session_ports *ports)
{
    s->calls = calls;
    s->ports = ports;
}

int edit_session_on(const edit_session *s)
{
    return s->edit.slot != 0;
}

int edit_session_holds(const edit_session *s, uint32_t kit)
{
    return s->edit.slot && s->edit.kit == kit;
}

int32_t edit_session_begin(edit_session *s, uint8_t slot)
{
    if (s->edit.slot)
        return DK_E_BUSY;
    int32_t r = s->ports->keys_take();
    if (r != 0)
        return r;
    r = edit_begin(&s->edit, s->calls, slot);
    if (r != 0) {
        s->ports->keys_give();
        return r;
    }
    s->yes = (yes_key){0, 0};
    s->still = 0;
    s->away = 0;
    s->recording = 0;
    return 0;
}

/* One look of EDIT and what follows from it. 0 when EDIT has ended. */
static int look(edit_session *s)
{
    const uint8_t slot = s->edit.slot;
    const edit_seen seen = edit_pass(&s->edit, s->calls);
    if (seen == EDIT_SEEN_GONE || seen == EDIT_SEEN_SOUND) {
        s->ports->keys_give();
        if (seen == EDIT_SEEN_SOUND)
            warn(s, "EDIT ENDED: NEW SOUND");
        return 0;
    }
    s->away = seen == EDIT_SEEN_AWAY;
    s->recording = seen == EDIT_SEEN_RECORDING;
    if (seen == EDIT_SEEN_TURN)
        s->still = 0;
    else if (s->still < QUIET_PASSES)
        s->still++;
    if (seen == EDIT_SEEN_MAX) {
        header_line line;
        snapshot_words_max(slot, &line);
        s->ports->note(&line);
    }
    if (seen == EDIT_SEEN_NO_ROOM)
        warn(s, snapshot_words_refusal(DK_E_SET_FULL));
    return 1;
}

int edit_session_pass(edit_session *s, header_line *out)
{
    if (!s->edit.slot || !look(s))
        return 0;
    const snapshot_words_edit_line line = {
        s->edit.slot, s->edit.pattern, s->edit.taken.count, s->still >= QUIET_PASSES,
        s->away,      s->recording};
    snapshot_words_edit(&line, out);
    return 1;
}

static int32_t finish(edit_session *s, int save)
{
    if (!s->edit.slot || !look(s) || s->away)
        return 1; /* another pattern: the line says where to go */
    const uint8_t slot = s->edit.slot;
    const int32_t r = save ? edit_save(&s->edit, s->calls) : edit_cancel(&s->edit, s->calls);
    if (r == EDIT_SAVED) {
        warn(s, "SAVED, YES AGAIN");
        return r;
    }
    if (r != 0) {
        warn(s, r == DK_E_SET_FULL ? "NOT SAVED: NO ROOM" : snapshot_words_refusal(r));
        return r;
    }
    s->ports->keys_give();
    if (save) {
        header_line line;
        snapshot_words_saved(slot, !s->edit.taken.count, &line);
        s->ports->note(&line);
    }
    return 0;
}

void edit_session_yes_down(edit_session *s)
{
    yes_key_press(&s->yes);
}

int32_t edit_session_yes_up(edit_session *s)
{
    return yes_key_release(&s->yes) ? finish(s, 1) : 1;
}

int32_t edit_session_no_up(edit_session *s)
{
    return finish(s, 0);
}

void edit_session_chord(edit_session *s)
{
    yes_key_used(&s->yes);
}

void edit_session_drop(edit_session *s)
{
    if (s->edit.slot) {
        edit_drop(&s->edit, s->calls);
        s->ports->keys_give();
    }
}
