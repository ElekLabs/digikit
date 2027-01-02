/* The DSP's fault table as the ColdFire last had it (dl_diag; the layout is in src/dsp/dsp-link.inc). The DSP sends it only while asked: a table
 * that has not come for some blocks is not known any more. */
#ifndef DL_TABLE_H
#define DL_TABLE_H

#define DL_DG_MAGIC 0xD1A6u /* low half of diagnostic word 0; the high half is the word count */
#define DL_DG_WORDS 32u
#define DL_TABLE_FRESH                                                                             \
    8u /* blocks a table stays the current one: more than the frames the link is behind */

typedef struct DlTable {
    unsigned int words[DL_DG_WORDS];
    unsigned int fresh; /* blocks left before the words are too old; 0: not known */
} DlTable;

/* Takes the table of a reply record when it has one. Call once a block. */
void dl_table_observe(DlTable *table, const volatile void *record);

/* The first `n` words (at most DL_DG_WORDS), DK_REPLY_UNKNOWN each when the table is not current. Returns the number written. */
unsigned int dl_table_read(const DlTable *table, unsigned int *out, unsigned int n);

#endif
