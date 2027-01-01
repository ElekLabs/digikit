/* Host driver for the header line (header_state.c) and the key of a snapshot (slot_key.c) over fakes. A failed check aborts. */
#undef NDEBUG
#include <assert.h>

#include "fake.h"

#include "../src/c/keys/slot_key.h"
#include "../src/c/line/header_state.h"

static int lines_left;

static int source(header_line *out)
{
    out->words[0] = 'S';
    return lines_left-- > 0;
}

/* a note lasts a second and covers the source; the view opens once and shuts when there is nothing to show */
static void the_line(void)
{
    static header_state s;
    header_line note = {0, "N", ""};
    header_state_note(&s, &note);
    assert(header_state_pass(&s) == HEADER_OPENS);
    header_state_opened(&s);
    assert(header_state_line(&s)->words[0] == 'N');
    lines_left = 30;
    header_state_follow(&s, source);
    for (int i = 0; i < 19; i++)
        assert(header_state_pass(&s) == HEADER_KEEP && header_state_line(&s)->words[0] == 'N');
    assert(header_state_pass(&s) == HEADER_KEEP && header_state_line(&s)->words[0] == 'S');
    while (lines_left > 0)
        assert(header_state_pass(&s) == HEADER_KEEP);
    assert(header_state_pass(&s) == HEADER_SHUTS && !header_state_line(&s));
    assert(header_state_pass(&s) == HEADER_KEEP);
    header_state_closed(&s);
    assert(header_state_pass(&s) == HEADER_STOP);

    header_state_note(&s, &note);
    header_state_clear(&s);
    assert(!header_state_line(&s));
}

static int page_open, shown, noted;

static int show_on_page(const snapshots_answer *answer)
{
    (void)answer;
    shown += page_open;
    return page_open;
}

static void note(const header_line *line)
{
    (void)line;
    noted++;
}

static int32_t take(void)
{
    return 0;
}

static void give(void)
{
}

/* the key says what it did on the open page, else over the firmware's page; during an EDIT it only marks the YES that is held */
static void the_key(void)
{
    static const slot_key_ports ports = {show_on_page, note};
    static const edit_session_ports session_ports = {take, give, note};
    static edit_session session;
    snapshots_answer answer;
    fake_reset();
    edit_session_init(&session, &fake_calls, &session_ports);
    assert(slot_key(&session, &ports, 4, &answer) && answer.said == SNAPSHOTS_EMPTY);
    assert(noted == 1 && !shown);
    page_open = 1;
    assert(slot_key(&session, &ports, 4, &answer) && shown == 1 && noted == 1);

    assert(edit_session_begin(&session, 2) == 0 && edit_session_holds(&session, fake.kit));
    assert(!edit_session_holds(&session, fake.kit + 1));
    /* the timer leaves EDIT's way back alone */
    slot_key_tick(&session);
    assert(edit_session_on(&session));
    edit_session_yes_down(&session);
    assert(!slot_key(&session, &ports, 4, &answer) && shown == 1 && noted == 1);
    assert(edit_session_yes_up(&session) == 1 && edit_session_on(&session));
    edit_session_drop(&session);
    assert(!fake.blocks);
}

int main(void)
{
    the_line();
    the_key();
    return 0;
}
