/* Our words in the reply record copy, read through one copy of the reader (<dk/platform/reply_words.h>): it is inlined at every call otherwise. */
#ifndef DL_REPLY_H
#define DL_REPLY_H

/* Word `w` of the rows of the record copy `rec` (DK_REPLY_STATS, DK_REPLY_DIAG, DK_REPLY_ACK). */
unsigned int dl_reply_word(const volatile void *rec, unsigned int w);

#endif
