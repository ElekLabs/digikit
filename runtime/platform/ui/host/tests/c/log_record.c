/* The log events that the C sources under test emit (`dk_log_event`, defined in tests/c/remote_fake.c), kept for the tests of the events of core/ui. */
#include <stdint.h>

#define EVENTS 16
static uint32_t ev[EVENTS][6];
static int n;

void log_record(uint32_t kind, uint32_t flags, const uint32_t *a)
{
    if (n < EVENTS) {
        ev[n][0] = kind;
        ev[n][1] = flags;
        for (int i = 0; i < 4; i++)
            ev[n][2 + i] = a[i];
    }
    n++;
}

void lg_reset(void)
{
    n = 0;
}

/* The events since the reset. */
int lg_count(void)
{
    return n;
}

/* Word `w` of event `i`: 0 the kind, 1 the flags, 2 to 5 the first four argument words. */
uint32_t lg_word(int i, int w)
{
    return ev[i][w];
}
