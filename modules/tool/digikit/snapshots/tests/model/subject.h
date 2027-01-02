/* subject: the module as the model drives it: the keys, the passes of its timer and its end. */
#ifndef DK_SNAPSHOTS_MODEL_SUBJECT_H
#define DK_SNAPSHOTS_MODEL_SUBJECT_H
#include <stdint.h>

typedef enum subject_said {
    SUBJECT_NOTHING, /* nothing to do */
    SUBJECT_ON,
    SUBJECT_OFF,
    SUBJECT_DONE, /* EDIT began, was saved or cancelled, or what broke off was put back */
    SUBJECT_REFUSED,
    SUBJECT_STILL_ON, /* the place changed, the way back took no write: the snapshot or EDIT is still on */
} subject_said;

typedef struct subject_answer {
    subject_said said;
    int32_t status; /* of a refusal */
} subject_answer;

/* The module is loaded anew: all that it holds in memory is gone. */
void subject_load(void);
/* The module ends. */
void subject_unload(void);
subject_answer subject_press(uint8_t slot);
subject_answer subject_edit(uint8_t slot);
subject_answer subject_yes(void);
subject_answer subject_no(void);
subject_answer subject_put_back(void);
/* REMOVE, COPY, PASTE and CLEAR, each on a page that was just opened: REFUSED when the screen says why, NOTHING with nothing to do, and during EDIT, when the page
   does not open. */
subject_answer subject_remove(uint8_t slot, uint32_t item, uint32_t track);
subject_answer subject_copy(uint8_t slot);
subject_answer subject_paste(uint8_t slot);
subject_answer subject_clear(uint8_t slot);
/* Makes snapshot `slot` the A or the B end of MORPH: nothing during EDIT, when the page does not open. */
subject_answer subject_set_end(int is_b, uint8_t slot);
/* A value for the parameter of MORPH, and one pass: NOTHING without a change of the position, without A and B, and when neither has a knob. */
subject_answer subject_morph(int32_t position);
/* YES on the page of MORPH. */
subject_answer subject_morph_off(void);
/* The page opens. */
void subject_open(void);
/* One pass of the module's timers. */
void subject_pass(void);
/* The slot whose EDIT runs, 0 for none. */
uint8_t subject_editing(void);
/* Whether YES and NO are still taken from the firmware. */
int subject_keys_taken(void);
/* The snapshot that is on in the live kit. */
uint8_t subject_on(void);
uint8_t subject_broke(void);
/* The value that snapshot `slot` saves for `item` of `track`: 0 when it does not hold that knob. */
int subject_snapshot_value(uint8_t slot, uint32_t item, uint32_t track, int16_t *value);
/* Whether the saved way back of `kit` holds a knob of another track than `tracks`. */
int subject_way_back_keeps(uint32_t kit, uint32_t tracks);
/* Whether the saved way back of `kit` holds the knob. */
int subject_way_back_holds(uint32_t kit, uint32_t track, uint32_t item);
/* The module reads the way back of the live kit as for a key, and writes no knob. */
void subject_see_replaced(void);
/* A snapshot that is there from the start. */
void subject_store(uint8_t slot, const uint8_t (*knobs)[2], int count, int16_t value);

#endif
