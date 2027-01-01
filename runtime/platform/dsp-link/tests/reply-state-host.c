/* The host build of what core/dsp-link keeps of the DSP's replies (beat.c, table.c, ask.c, reply.c), driven by commands on stdin. */
#include <stdio.h>
#include <string.h>

#include "ask.c"
#include "beat.c"
#include "reply.c"
#include "table.c"

static unsigned char record[0xabc];

static void put_word(unsigned int w, unsigned int v)
{
    unsigned int i;
    for (i = 0; i < 4u; i++)
        record[DK_REPLY_BYTE(DK_REPLY_DIAG + w, i)] = (unsigned char)(v >> (8u * i));
}

int main(void)
{
    static DlBeat beat;
    static DlTable table;
    static DlAsk ask;
    char line[128];
    while (fgets(line, sizeof line, stdin)) {
        unsigned int a = 0, b = 0;
        if (sscanf(line, "beat %x", &a) == 1) {
            dl_beat_observe(&beat, a);
            printf("%u %u\n", beat.seen, beat.blocks);
        } else if (sscanf(line, "fault %x", &a) == 1) {
            dl_ask_observe(&ask, a);
            printf("%d\n", dl_ask_wanted(&ask, 0));
        } else if (sscanf(line, "sent %u", &a) == 1) {
            while (a--)
                dl_ask_sent(&ask);
            printf("%d %d\n", dl_ask_wanted(&ask, 0), dl_ask_wanted(&ask, 1));
        } else if (sscanf(line, "table %x %x", &a, &b) == 2) {
            /* a record with the table: word a holds b */
            memset(record, 0, sizeof record);
            put_word(0, DL_DG_MAGIC | (DL_DG_WORDS << 16));
            put_word(a, b);
            dl_table_observe(&table, record);
            printf("ok\n");
        } else if (sscanf(line, "none %u", &a) == 1) {
            memset(record, 0x11, sizeof record);
            while (a--)
                dl_table_observe(&table, record);
            printf("ok\n");
        } else if (sscanf(line, "read %x", &a) == 1) {
            unsigned int out[DL_DG_WORDS];
            dl_table_read(&table, out, DL_DG_WORDS);
            printf("%x\n", out[a]);
        }
    }
    return 0;
}
