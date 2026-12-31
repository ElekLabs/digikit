/* edit_session: the running EDIT and its keys YES and NO: what each key and each pass of the timer does, and the words of its line. The keys are taken only while
   an EDIT runs (F of rules/rules.h): every way EDIT ends gives them back. What takes the keys and shows a note is behind `edit_session_ports`. */
#ifndef DK_SNAPSHOTS_EDIT_SESSION_H
#define DK_SNAPSHOTS_EDIT_SESSION_H
#include "../line/header_state.h"
#include "edit.h"
#include "yes_key.h"

typedef struct edit_session_ports {
    /* YES and NO are EDIT's from now: 0, or why not */
    int32_t (*keys_take)(void);
    void (*keys_give)(void);
    void (*note)(const header_line *line);
} edit_session_ports;

typedef struct edit_session {
    edit edit;
    yes_key yes;
    uint32_t still; /* passes since the last turn */
    uint8_t away, recording;
    const snapshots_calls *calls;
    const edit_session_ports *ports;
} edit_session;

void edit_session_init(edit_session *s, const snapshots_calls *calls,
                       const edit_session_ports *ports);
/* Begins the EDIT of `slot`: 0, or why not (edit_begin, or what `keys_take` says; DK_E_BUSY while one runs). */
int32_t edit_session_begin(edit_session *s, uint8_t slot);
int edit_session_on(const edit_session *s);
/* Whether the way back of `kit` is EDIT's now: the watch looks at every other one. */
int edit_session_holds(const edit_session *s, uint32_t kit);
/* One pass: the line of the EDIT in `out`; 0 when there is none any more. */
int edit_session_pass(edit_session *s, header_line *out);
void edit_session_yes_down(edit_session *s);
/* The release of YES or NO: saves or cancels. 0 when EDIT has ended by it, 1 when the key did nothing, or why EDIT stays. */
int32_t edit_session_yes_up(edit_session *s);
int32_t edit_session_no_up(edit_session *s);
/* A snapshot's key came: it does nothing during EDIT, and the YES that is held does not save. */
void edit_session_chord(edit_session *s);
/* At unload: the way back in the project stays. */
void edit_session_drop(edit_session *s);

#endif
