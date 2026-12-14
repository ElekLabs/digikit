/* Host test of src/cf/key_subscribers.c: the slots (first free, full, duplicate, unsubscribe and reuse) and the walk over them (slot order, every subscriber is called, empty passes to the stock walker).
 * The capture rules are key-capture-host.c's. The walker shim (key-walk.s) and the entries of the info table are the patchkit rig test's (packages/patchkit/tests/key_subscribers.rs). */
#include <stdio.h>
#include <string.h>
#include "cf/key_subscribers.h"
#include "cf/key_walk.h"

static int failed;
#define CHECK(c)                                                                                   \
    do {                                                                                           \
        if (!(c)) {                                                                                \
            printf("%s:%d: check failed: %s\n", __FILE__, __LINE__, #c);                           \
            failed = 1;                                                                            \
        }                                                                                          \
    } while (0)

/* five subscribers that log their call in `order` and answer what `answer[i]` says */
static int order[16], calls;
static uint32_t answer[6];
static void *seen_vc, *seen_ev;

#define SUB(n)                                                                                     \
    static uint32_t sub##n(void *vc, const void *ev)                                               \
    {                                                                                              \
        order[calls++] = n;                                                                        \
        seen_vc = vc;                                                                              \
        seen_ev = (void *)ev;                                                                      \
        return answer[n];                                                                          \
    }
SUB(0)
SUB(1)
SUB(2)
SUB(3)
SUB(4)

static key_subscriber const subs[] = {sub0, sub1, sub2, sub3, sub4};

/* subscribers that fill the remaining slots (KEY_SUBSCRIBER_SLOTS - 4) without logging a call */
#define FILLER(n)                                                                                  \
    static uint32_t filler##n(void *vc, const void *ev)                                            \
    {                                                                                              \
        (void)vc;                                                                                  \
        (void)ev;                                                                                  \
        return 0;                                                                                  \
    }
FILLER(0)
FILLER(1)
FILLER(2)
FILLER(3)
FILLER(4)
FILLER(5)
FILLER(6)
FILLER(7)
FILLER(8)
FILLER(9)
FILLER(10)
FILLER(11)
static key_subscriber const fillers[] = {filler0, filler1, filler2, filler3, filler4,  filler5,
                                         filler6, filler7, filler8, filler9, filler10, filler11};
#define N_FILLERS (sizeof fillers / sizeof fillers[0])

static void clear(void)
{
    for (unsigned i = 0; i < 5; i++)
        key_unsubscribe(subs[i]);
    for (unsigned i = 0; i < N_FILLERS; i++)
        key_unsubscribe(fillers[i]);
    memset(answer, 0, sizeof answer);
    calls = 0;
}

/* a press of a key that is up: each call takes the next key, so the capture table (the rules of key-capture-host.c) never turns a press into a repeat */
static uint32_t press(void *vc, void *ev)
{
    static uint32_t code;
    ((uint32_t *)ev)[3] = code++ % 60u;
    return key_walk(vc, ev);
}

int main(void)
{
    int vc;
    struct {
        uint32_t pad[3], code, flags;
    } ev = {{0}, 0, 1}; /* the KeyEvent: code at +0xc, flags at +0x10 */

    /* empty: the stock walker runs */
    CHECK(press(&vc, &ev) == 0);

    /* slots in order; full; duplicate; null */
    CHECK(key_subscribe(sub0) == 0);
    CHECK(key_subscribe(sub1) == 1);
    CHECK(key_subscribe(sub2) == 2);
    CHECK(key_subscribe(sub3) == 3);
    for (unsigned i = 0; i < N_FILLERS; i++)
        CHECK(key_subscribe(fillers[i]) == (int)(4 + i));
    CHECK(4 + N_FILLERS == KEY_SUBSCRIBER_SLOTS);
    CHECK(key_subscribe(sub4) == KEYS_FULL);
    CHECK(key_subscribe(sub2) == KEYS_DUPLICATE);
    CHECK(key_subscribe(0) == KEYS_NONE);

    /* none consumes: all run in slot order with the same arguments, the stock walker runs */
    CHECK(press(&vc, &ev) == 0);
    CHECK(calls == 4 && order[0] == 0 && order[1] == 1 && order[2] == 2 && order[3] == 3);
    CHECK(seen_vc == &vc && seen_ev == &ev);

    /* a claim consumes the event; every subscriber is still called, in slot order */
    calls = 0;
    answer[1] = 1;
    answer[2] = 1;
    CHECK(press(&vc, &ev) == 1);
    CHECK(calls == 4 && order[0] == 0 && order[1] == 1 && order[2] == 2 && order[3] == 3);

    /* a freed slot is reused first (slot order: the walk follows slots, not subscription order) */
    CHECK(key_unsubscribe(sub1) == KEYS_OK);
    CHECK(key_unsubscribe(sub1) == KEYS_NONE);
    CHECK(key_unsubscribe(0) == KEYS_NONE);
    CHECK(key_subscribe(sub4) == 1);
    calls = 0;
    memset(answer, 0, sizeof answer);
    answer[4] = 1;
    CHECK(press(&vc, &ev) == 1);
    CHECK(calls == 4 && order[0] == 0 && order[1] == 4);

    /* every subscriber gone: empty again */
    clear();
    CHECK(press(&vc, &ev) == 0 && calls == 0);
    CHECK(key_subscribe(sub3) == 0);

    clear();
    if (!failed)
        printf("ok\n");
    return failed;
}
