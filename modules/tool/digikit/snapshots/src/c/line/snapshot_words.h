/* snapshot_words: the texts of the header line over the firmware's page and of the page's refusals. */
#ifndef DK_SNAPSHOTS_WORDS_H
#define DK_SNAPSHOTS_WORDS_H
#include "../snapshot/snapshots.h"
#include "header_screen.h"

/* What the line of a running EDIT says. */
typedef struct snapshot_words_edit_line {
    uint8_t slot;
    uint8_t pattern; /* of the EDIT, 0 to 127 */
    uint8_t knobs;
    uint8_t quiet;     /* a moment without input has passed */
    uint8_t away;      /* another pattern is selected */
    uint8_t recording; /* live recording runs */
} snapshot_words_edit_line;

/* Why something was refused. */
const char *snapshot_words_refusal(int32_t status);
/* What a snapshot's key did. */
void snapshot_words_answer(const snapshots_answer *answer, header_line *out);
void snapshot_words_edit(const snapshot_words_edit_line *edit, header_line *out);
/* A line of one refusal, with the warn icon. */
void snapshot_words_warn(const char *words, header_line *out);
/* "EDIT 3: MAX 48 KNOBS" */
void snapshot_words_max(uint8_t slot, header_line *out);
/* What a change of a saved place says for its `status`: "COPY SNAPSHOT 3" for 0, `did` being the word of the change; why it was refused; or "SNAPSHOT 3 STILL ON"
   for SAVED_PLACE_STILL_ON. */
void snapshot_words_change(const char *did, uint8_t slot, int32_t status, char *out, uint32_t cap);
void snapshot_words_saved(uint8_t slot, int empty, header_line *out);

#endif
