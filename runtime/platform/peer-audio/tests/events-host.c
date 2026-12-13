#include "../src/main/events.h"
#include <dk/gen/log_kinds.h>
#include <assert.h>
#include <string.h>

/* The host tests of the MAIN drain of the peer events: it gives each boot step and ring record once, restarts with a new generation, reads nothing and logs nothing
 * without a listener, and reports a window it does not know once. */

static PeerAudioEvents window;
volatile PeerAudioEvents *const peer_audio_events = &window;

static void boot(uint32_t generation)
{
    memset(&window, 0, sizeof(window));
    window.magic = PEER_EVENTS_MAGIC;
    window.version_cpu = (PEER_EVENTS_VERSION << 16) | PEER_CPU_PEER;
    window.generation = generation;
}

static void step(uint32_t n, uint32_t detail)
{
    window.detail[n - 1] = detail;
    window.step = n;
}

static void push(uint32_t code, uint32_t a, uint32_t b, uint32_t c)
{
    PeerEventRecord *r = &window.ring[window.head & (PEER_EVENT_SLOTS - 1)];
    r->code = code;
    r->arg[0] = a;
    r->arg[1] = b;
    r->arg[2] = c;
    ++window.head;
}

static uint32_t drain(PeerLogEvent *e)
{
    return peer_audio_events_next(1, e);
}

static void test_nothing_without_a_listener(void)
{
    PeerLogEvent e;
    boot(1);
    step(1, 0x40100000);
    push(PEER_EVENT_GUARD, 1, 2, 3);
    /* not listening: no event, and the window's enable word is not touched while it was never set */
    window.enable = 0x1234;
    assert(peer_audio_events_next(0, &e) == 0);
    assert(window.enable == 0x1234);
    /* listening sets it; the sink going away clears it, once */
    assert(drain(&e) == 1);
    assert(window.enable == 1);
    assert(peer_audio_events_next(0, &e) == 0);
    assert(window.enable == 0);
    window.enable = 7;
    assert(peer_audio_events_next(0, &e) == 0 && window.enable == 7);
}

static void test_boot_steps_and_records_once_in_order(void)
{
    PeerLogEvent e;
    boot(3);
    step(1, 0x40009000);
    step(2, 0);
    assert(drain(&e) == 1 && e.kind == DK_LOG_PEER_STAGE && e.arg[0] == 3 && e.arg[1] == 1 &&
           e.arg[2] == 0x40009000);
    assert(drain(&e) == 1 && e.kind == DK_LOG_PEER_STAGE && e.arg[1] == 2 && e.arg[2] == 0);
    assert(drain(&e) == 0);
    /* the steps the drain has given are not given again, the next one is */
    step(3, 0x44202800);
    assert(drain(&e) == 1 && e.arg[1] == 3 && e.arg[2] == 0x44202800);
    assert(drain(&e) == 0);

    push(PEER_EVENT_GUARD, 1, 5, 0);
    push(PEER_EVENT_GUARD, 2, 6, 1);
    assert(drain(&e) == 1 && e.kind == DK_LOG_PEER_EVENT && e.arg[0] == 3 &&
           e.arg[1] == PEER_EVENT_GUARD && e.arg[2] == 1 && e.arg[3] == 5);
    assert(drain(&e) == 1 && e.arg[2] == 2 && e.arg[3] == 6 && e.arg[4] == 1);
    assert(drain(&e) == 0 && drain(&e) == 0);
}

static void test_a_new_generation_starts_again(void)
{
    PeerLogEvent e;
    boot(1);
    step(2, 9);
    push(PEER_EVENT_GUARD, 1, 1, 0);
    uint32_t n = 0;
    while (drain(&e))
        ++n;
    assert(n == 2 + 1);
    window.generation = 2;
    window.step = 1;
    window.head = 0;
    window.detail[0] = 0x4000;
    assert(drain(&e) == 1 && e.arg[0] == 2 && e.arg[1] == 1 && e.arg[2] == 0x4000);
    assert(drain(&e) == 0);
}

static void test_the_ring_wraps_and_counts_what_it_lost(void)
{
    PeerLogEvent e;
    boot(5);
    while (drain(&e))
        ;
    /* the ring holds PEER_EVENT_SLOTS: two more than that, unread, loses two and keeps the newest */
    for (uint32_t i = 0; i < PEER_EVENT_SLOTS + 2; ++i)
        push(PEER_EVENT_GUARD, 10 + i, 0, 0);
    assert(drain(&e) == 1 && e.kind == DK_LOG_PEER_EVENT && e.arg[1] == PEER_EVENT_LOST &&
           e.arg[2] == 2);
    for (uint32_t i = 0; i < PEER_EVENT_SLOTS; ++i) {
        assert(drain(&e) == 1 && e.arg[1] == PEER_EVENT_GUARD && e.arg[2] == 10 + 2 + i);
    }
    assert(drain(&e) == 0);
    /* the head runs on past a wrap of the slot index without a gap */
    push(PEER_EVENT_GUARD, 99, 0, 0);
    assert(drain(&e) == 1 && e.arg[2] == 99 && drain(&e) == 0);
}

static void test_a_window_of_another_format_is_reported_once(void)
{
    PeerLogEvent e;
    boot(1);
    window.version_cpu = ((PEER_EVENTS_VERSION + 1) << 16) | PEER_CPU_PEER;
    step(1, 1);
    assert(drain(&e) == 1 && e.kind == DK_LOG_PEER_EVENT && e.arg[1] == PEER_EVENT_BAD_WINDOW &&
           e.arg[2] == PEER_EVENTS_MAGIC && e.arg[3] == window.version_cpu);
    assert(drain(&e) == 0 && drain(&e) == 0);
    /* another magic is another report; a window nobody wrote (magic 0) is none */
    window.magic = 0x12345678;
    assert(drain(&e) == 1 && e.arg[1] == PEER_EVENT_BAD_WINDOW && e.arg[2] == 0x12345678);
    assert(drain(&e) == 0);
    memset(&window, 0, sizeof(window));
    assert(drain(&e) == 0);
    /* the window becomes ours: its steps are read as for any boot */
    boot(1);
    step(1, 7);
    assert(drain(&e) == 1 && e.kind == DK_LOG_PEER_STAGE && e.arg[2] == 7);
}

/* The peer's entry clears `enable` when it starts without the window's magic (a first boot, a restart): a drain that sits listening sets it again when the generation changes. */
static void test_a_restart_that_cleared_enable_is_enabled_again(void)
{
    PeerLogEvent e;
    boot(7);
    step(1, 5);
    assert(drain(&e) == 1 && window.enable == 1);
    boot(8); /* the new boot zeroes the window, enable with it */
    assert(window.enable == 0);
    step(1, 6);
    assert(drain(&e) == 1 && e.arg[0] == 8 && window.enable == 1);
    /* a listener that went away stays disabled across the same generation's reads */
    assert(peer_audio_events_next(0, &e) == 0 && window.enable == 0);
}

int main(void)
{
    test_nothing_without_a_listener();
    test_boot_steps_and_records_once_in_order();
    test_a_new_generation_starts_again();
    test_the_ring_wraps_and_counts_what_it_lost();
    test_a_window_of_another_format_is_reported_once();
    test_a_restart_that_cleared_enable_is_enabled_again();
    return 0;
}
