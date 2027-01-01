#include "table.h"

#include "reply.h"
#include <dk/platform/gen/reply_words.h>

void dl_table_observe(DlTable *table, const volatile void *record)
{
    unsigned int j;
    if (dl_reply_word(record, DK_REPLY_DIAG) != (DL_DG_MAGIC | (DL_DG_WORDS << 16))) {
        if (table->fresh != 0u)
            table->fresh--;
        return;
    }
    for (j = 0; j < DL_DG_WORDS; j++)
        table->words[j] = dl_reply_word(record, DK_REPLY_DIAG + j);
    table->fresh = DL_TABLE_FRESH;
}

unsigned int dl_table_read(const DlTable *table, unsigned int *out, unsigned int n)
{
    unsigned int j;
    unsigned int count = DL_DG_WORDS > n ? n : DL_DG_WORDS;
    for (j = 0; j < count; j++)
        out[j] = table->fresh != 0u ? table->words[j] : DK_REPLY_UNKNOWN;
    return count;
}
