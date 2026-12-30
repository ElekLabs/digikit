#include "../src/main/events.h"
#include "../src/main/peer_link.h"
#include "../src/main/transport.h"
#include <dk/shared/log_kinds.h>
#include <assert.h>
#include <stdbool.h>
#include <string.h>

/* The host tests of the MAIN drain of the peer events: it gives each boot step and ring record once, restarts with a new generation, reads nothing and logs nothing
 * without a listener, and reports a window it does not know once. */

static PeerAudioEvents window;
volatile PeerAudioEvents *const peer_audio_events = &window;

/* PeerLink and the transport are fakes: the drain only ticks them once for each call and passes on the link's events after its own. */
static unsigned polls, services, listen_calls;
static bool listening_now;
static unsigned link_events; /* state changes the fake link has queued */
void peer_link_poll(void)
{
    ++polls;
}
void peer_audio_service(void)
{
    ++services;
}
void peer_link_listen(bool listening)
{
    ++listen_calls;
    listening_now = listening;
}
bool peer_link_event_next(PeerLogEvent *out)
{
    if (!link_events)
        return false;
    out->kind = DK_LOG_PEER_EVENT;
    out->arg[1] = PEER_EVENT_LINK;
    out->arg[2] = link_events--;
    return true;
}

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

/* A drain that does not listen consumes nothing: the boot steps stay in the window, so a sink attached later still sees where the peer's boot stopped. */
static void test_boot_steps_wait_for_a_listening_drain(void)
{
    PeerLogEvent e;
    boot(50);
    step(1, 10);
    assert(peer_audio_events_next(0, &e) == 0);
    step(2, 20);
    step(3, 30);
    assert(peer_audio_events_next(0, &e) == 0);
    for (uint32_t n = 1; n <= 3; n++) {
        assert(drain(&e) == 1 && e.kind == DK_LOG_PEER_STAGE && e.arg[0] == 50 && e.arg[1] == n &&
               e.arg[2] == n * 10);
    }
    assert(drain(&e) == 0);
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

/* The drain is the UI pass's tick: the link and the transport run in every call, listener or not, and the link's state changes come after the window's own events. */
static void test_the_drain_ticks_the_link_and_passes_on_its_events(void)
{
    PeerLogEvent e;
    boot(40);
    unsigned p = polls, sv = services;
    assert(peer_audio_events_next(0, &e) == 0);
    assert(polls == p + 1 && services == sv + 1 && !listening_now);
    link_events = 2;
    assert(peer_audio_events_next(0, &e) == 0); /* not listening: the link's events are not given */
    step(1, 5);
    assert(drain(&e) == 1 && e.kind == DK_LOG_PEER_STAGE && listening_now);
    assert(drain(&e) == 1 && e.arg[1] == PEER_EVENT_LINK && e.arg[2] == 2);
    assert(drain(&e) == 1 && e.arg[1] == PEER_EVENT_LINK && e.arg[2] == 1);
    assert(drain(&e) == 0);
}

/* entry.s clears `enable` when the first boot finds no record area, after a listener may have set it: a new generation sets it again. */
static void test_a_new_generation_sets_enable_again(void)
{
    PeerLogEvent e;
    boot(41);
    assert(drain(&e) == 0 && window.enable == 1);
    window.enable = 0;                            /* the first boot of the peer cleared it */
    assert(drain(&e) == 0 && window.enable == 0); /* the same generation: left alone */
    window.generation = 42;
    assert(drain(&e) == 0 && window.enable == 1);
    assert(peer_audio_events_next(0, &e) == 0 &&
           window.enable == 0); /* a sink that goes clears it */
}

int main(void)
{
    test_nothing_without_a_listener();
    test_boot_steps_wait_for_a_listening_drain();
    test_boot_steps_and_records_once_in_order();
    test_a_new_generation_starts_again();
    test_the_ring_wraps_and_counts_what_it_lost();
    test_a_window_of_another_format_is_reported_once();
    test_the_drain_ticks_the_link_and_passes_on_its_events();
    test_a_new_generation_sets_enable_again();
    return 0;
}
