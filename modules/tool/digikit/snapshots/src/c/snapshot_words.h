/* snapshot_words: the texts of the header line over the firmware's page and of the page's refusals. */
#ifndef DK_SNAPSHOTS_WORDS_H
#define DK_SNAPSHOTS_WORDS_H
#include "edit.h"
#include "header_screen.h"

/* Why something was refused. */
const char *snapshot_words_refusal(int32_t status);
/* What a snapshot's key did. */
void snapshot_words_answer(const snapshots_answer *answer, header_line *out);
/* The line of a running EDIT; `quiet`: a moment without input has passed; `away`: another pattern is selected. */
void snapshot_words_edit(const edit *e, int quiet, int away, header_line *out);
/* A line of one refusal, with the warn icon. */
void snapshot_words_warn(const char *words, header_line *out);
/* "EDIT 3: MAX 48 KNOBS" */
void snapshot_words_max(uint8_t slot, header_line *out);
void snapshot_words_saved(uint8_t slot, int empty, header_line *out);

#endif
