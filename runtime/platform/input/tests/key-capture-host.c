/* Host test of KeyCapture and the key walk (src/cf/key_capture.c, key_walk.c): the rules of docs/plans/shortcuts.md 8.5 over scripted key events, fake subscribers and a fake route function. No firmware.
 * One named case per behaviour. `key-capture-host NAME` runs one case and prints "ok"; `key-capture-host --list` prints the names, one per line (key-subscribers.test.ts reports each as a test). */
#include <stdio.h>
#include <string.h>
#include "cf/key_walk.h"
#include "cf/key_subscribers.h"

static int failed;
#define CHECK(c)                                                                                   \
    do {                                                                                           \
        if (!(c)) {                                                                                \
            printf("%s:%d: check failed: %s\n", __FILE__, __LINE__, #c);                           \
            failed = 1;                                                                            \
        }                                                                                          \
    } while (0)

/* a KeyEvent as the walker reads it: the code at +0xc, the flags at +0x10 */
typedef struct {
    uint32_t pad[3];
    uint32_t code;
    uint32_t flags;
} event;

#define DOWN 0x01u   /* press */
#define REPEAT 0x09u /* a repeat: the press bit and the repeat bit (3) */
#define UP 0x10u     /* release: bit 0 clear */

static key_capture cap;

/* two subscribers: each logs its events and claims what `claim[i]` says (a nonzero answer to any event) */
static int seen[2][8], nseen[2];
static uint32_t
    claim_code[2]; /* the key the subscriber answers 1 for (any event of it); 0xffff: none */
static uint32_t sub_event(int i, const void *ev)
{
    const event *e = ev;
    if (nseen[i] < 8)
        seen[i][nseen[i]++] = (int)(e->flags << 8 | e->code);
    return e->code == claim_code[i];
}
static uint32_t sub0(void *vc, const void *ev)
{
    (void)vc;
    return sub_event(0, ev);
}
static uint32_t sub1(void *vc, const void *ev)
{
    (void)vc;
    return sub_event(1, ev);
}

/* the route function of core/ui: logs (cookie, code, flags) */
static uint32_t routed[16][3];
static int nrouted;
static int32_t route(uint32_t cookie, uint32_t code, uint32_t flags)
{
    if (nrouted < 16) {
        routed[nrouted][0] = cookie;
        routed[nrouted][1] = code;
        routed[nrouted][2] = flags;
        nrouted++;
    }
    return 1;
}

static void reset(void)
{
    memset(&cap, 0, sizeof cap);
    memset(seen, 0, sizeof seen);
    memset(nseen, 0, sizeof nseen);
    memset(routed, 0, sizeof routed);
    nrouted = 0;
    claim_code[0] = claim_code[1] = 0xffff;
    key_unsubscribe(sub0);
    key_unsubscribe(sub1);
    key_capture_route_set(&cap, route);
}

/* one event through the walk; returns the walk's answer (1 consumed) */
static uint32_t walk(uint32_t code, uint32_t flags)
{
    event e = {{0}, code, flags};
    return key_walk_with(&cap, 0, &e);
}

static uint32_t entry(uint32_t code)
{
    return cap.entry[code];
}

/* the cases: each starts from reset() and proves one behaviour */

static void a_key_nobody_claims_goes_to_the_stock_walker_and_is_clear_after_its_up(void)
{
    reset();
    CHECK(walk(5, DOWN) == 0);
    CHECK(entry(5) == receiver_firmware());
    CHECK(walk(5, UP) == 0);
    CHECK(entry(5) == 0);
}

static void a_press_with_the_repeat_flag_is_not_a_new_down_and_keeps_the_entry(void)
{
    reset();
    walk(5, DOWN);
    CHECK(walk(5, REPEAT) == 0);
    CHECK(!key_capture_new_down(&cap, 5));
    CHECK(entry(5) == receiver_firmware());
    CHECK(cap.counter[KC_STALE] == 0);
}

static void a_repeat_whose_down_was_skipped_passes_and_records_nothing(void)
{
    reset();
    CHECK(walk(6, REPEAT) == 0);
    CHECK(entry(6) == 0 && !key_capture_new_down(&cap, 6));
}

static void an_up_with_no_entry_passes(void)
{
    reset();
    CHECK(walk(9, UP) == 0);
    CHECK(entry(9) == 0);
}

static void a_view_that_takes_a_new_down_receives_its_repeat_and_up_through_route(void)
{
    reset();
    walk(7, DOWN);
    CHECK(key_capture_new_down(&cap, 7));
    key_capture_claim_view(&cap, 7, 0x0102);
    CHECK(entry(7) == receiver_routed(0x0102));
    CHECK(!key_capture_new_down(&cap, 7));
    CHECK(walk(7, REPEAT) == 1);
    CHECK(entry(7) == receiver_routed(0x0102));
    CHECK(walk(7, UP) == 1);
    CHECK(entry(7) == 0);
    CHECK(nrouted == 2 && routed[0][0] == 0x0102 && routed[0][1] == 7 && routed[0][2] == REPEAT &&
          routed[1][2] == UP);
}

static void a_claim_of_another_key_or_after_the_walk_moved_on_changes_nothing(void)
{
    reset();
    walk(7, DOWN);
    key_capture_claim_view(&cap, 8, 1);
    CHECK(entry(8) == 0 && entry(7) == receiver_firmware());
    walk(7, UP);
    key_capture_claim_view(&cap, 7, 1);
    CHECK(entry(7) == 0);
}

static void every_subscriber_sees_every_event_and_the_first_claimant_owns_the_key(void)
{
    reset();
    key_subscribe(sub0);
    key_subscribe(sub1);
    claim_code[0] = 3;
    claim_code[1] = 3;
    CHECK(walk(3, DOWN) == 1);
    CHECK(entry(3) == receiver_subscriber(0));
    CHECK(nseen[0] == 1 && nseen[1] == 1);
    CHECK(walk(3, REPEAT) == 1);
    claim_code[0] = 0xffff; /* the up is consumed whatever the subscriber returns */
    claim_code[1] = 0xffff;
    CHECK(walk(3, UP) == 1);
    CHECK(nseen[0] == 3 && nseen[1] == 3);
    CHECK(entry(3) == 0 && nrouted == 0);
}

static void the_up_of_a_claimed_key_is_consumed_and_a_second_up_passes(void)
{
    reset();
    key_subscribe(sub0);
    claim_code[0] = 4;
    CHECK(walk(4, DOWN) == 1);
    CHECK(walk(4, UP) == 1);
    CHECK(walk(4, UP) == 0);
}

static void
the_ups_of_a_hold_and_a_claimed_trigger_follow_their_own_entries_in_every_release_order(void)
{
    static const uint8_t order[6][3] = {{0, 1, 2}, {0, 2, 1}, {1, 0, 2},
                                        {1, 2, 0}, {2, 0, 1}, {2, 1, 0}};
    static const uint32_t keys[3] = {16, 17, 20};
    for (int o = 0; o < 6; o++) {
        reset();
        key_subscribe(sub0);
        claim_code[0] = keys[2];
        CHECK(walk(keys[0], DOWN) == 0);
        CHECK(walk(keys[1], DOWN) == 0);
        CHECK(walk(keys[2], DOWN) == 1);
        CHECK(entry(keys[0]) == receiver_firmware() && entry(keys[1]) == receiver_firmware());
        CHECK(entry(keys[2]) == receiver_subscriber(0));
        for (int i = 0; i < 3; i++) {
            uint32_t k = keys[order[o][i]];
            CHECK(walk(k, UP) == (k == keys[2]));
            CHECK(entry(k) == 0);
        }
    }
}

static void an_up_follows_its_own_entry_when_another_key_went_down_after_it(void)
{
    /* A down, B down, A up: no bitmap anywhere, A's up still reaches A's receiver and B's entry stays */
    reset();
    walk(10, DOWN);
    key_capture_claim_view(&cap, 10, 0x0201);
    walk(11, DOWN);
    CHECK(walk(10, UP) == 1);
    CHECK(entry(10) == 0 && entry(11) == receiver_firmware());
    CHECK(nrouted == 1 && routed[0][1] == 10);
}

static void an_up_goes_to_the_view_that_took_its_down_not_to_the_view_that_took_another_key(void)
{
    reset();
    walk(50, DOWN);
    key_capture_claim_view(&cap, 50, 0x0101);
    walk(51, DOWN);
    key_capture_claim_view(&cap, 51, 0x0202);
    CHECK(walk(50, UP) == 1 && routed[0][0] == 0x0101);
    CHECK(walk(51, UP) == 1 && routed[1][0] == 0x0202);
}

static void
a_closing_view_gets_a_synthetic_up_for_each_key_it_holds_and_the_real_up_is_consumed_once(void)
{
    reset();
    walk(12, DOWN);
    key_capture_claim_view(&cap, 12, 0x0301);
    walk(13, DOWN);
    key_capture_claim_view(&cap, 13, 0x0302);
    key_capture_unwind(&cap, 0x0301, 1);
    CHECK(nrouted == 1 && routed[0][0] == 0x0301 && routed[0][1] == 12 &&
          routed[0][2] == KEY_FLAG_SYNTHETIC);
    CHECK(entry(12) == receiver_orphan() && entry(13) == receiver_routed(0x0302));
    CHECK(walk(12, UP) == 1);
    CHECK(entry(12) == 0);
    CHECK(cap.counter[KC_ORPHAN] == 1);
    CHECK(nrouted == 1);
}

static void an_unload_orphans_the_keys_of_a_view_without_calling_it(void)
{
    reset();
    walk(14, DOWN);
    key_capture_claim_view(&cap, 14, 0x0401);
    key_capture_unwind(&cap, 0x0401, 0);
    CHECK(nrouted == 0 && entry(14) == receiver_orphan());
    CHECK(walk(14, REPEAT) == 1);
    CHECK(walk(14, UP) == 1 && entry(14) == 0);
}

static void a_subscriber_that_went_away_with_the_key_down_has_its_up_consumed_and_counted(void)
{
    reset();
    key_subscribe(sub0);
    claim_code[0] = 15;
    CHECK(walk(15, DOWN) == 1);
    key_unsubscribe(sub0);
    CHECK(walk(15, UP) == 1);
    CHECK(entry(15) == 0 && cap.counter[KC_ORPHAN] == 1);
}

static void a_subscriber_put_in_the_slot_of_the_one_that_left_receives_its_up_uncounted(void)
{
    /* the limit of 8.5a: the table is written by the platform table too, so a slot has no generation; the entry names the slot, and the new subscriber (which sees every event anyway) is
       the receiver. The up is consumed (the stock walker never saw the down) and is not counted as an orphan. */
    reset();
    key_subscribe(sub0);
    claim_code[0] = 15;
    walk(15, DOWN);
    key_unsubscribe(sub0);
    key_subscribe(sub1);
    CHECK(walk(15, UP) == 1);
    CHECK(nseen[1] == 1);
    CHECK(entry(15) == 0 && cap.counter[KC_ORPHAN] == 0);
}

static void a_key_index_of_64_or_more_passes_untracked_and_is_counted(void)
{
    reset();
    CHECK(walk(64, DOWN) == 0 && walk(64, UP) == 0);
    CHECK(walk(200, DOWN) == 0);
    CHECK(cap.counter[KC_RANGE] == 3);
    CHECK(!key_capture_new_down(&cap, 64));
}

static void the_trig_keys_of_the_syntakt_index_24_to_39_record_and_release_like_any_key(void)
{
    reset();
    CHECK(walk(24, DOWN) == 0 && entry(24) == receiver_firmware());
    CHECK(walk(24, UP) == 0 && entry(24) == 0);
    CHECK(walk(39, DOWN) == 0 && entry(39) == receiver_firmware());
    CHECK(walk(39, UP) == 0 && entry(39) == 0);
}

static void a_routed_key_with_no_route_function_is_consumed_as_an_orphan(void)
{
    reset();
    key_capture_route_set(&cap, 0);
    walk(20, DOWN);
    key_capture_claim_view(&cap, 20, 5);
    CHECK(walk(20, UP) == 1 && cap.counter[KC_ORPHAN] == 1);
}

static void
the_trigger_of_a_chord_is_consumed_and_the_hold_released_first_goes_to_the_firmware(void)
{
    reset();
    key_subscribe(sub0);
    claim_code[0] = 21;
    walk(20, DOWN);
    CHECK(walk(21, DOWN) == 1);
    CHECK(walk(21, REPEAT) ==
          1); /* holding the trigger while the hold is down: no second claim, still its own */
    CHECK(walk(20, UP) == 0);
    CHECK(entry(21) == receiver_subscriber(0));
    CHECK(walk(21, UP) == 1);
    CHECK(entry(20) == 0 && entry(21) == 0);
    CHECK(nseen[0] >= 3); /* the subscriber saw the hold's events too: its held state stays true */
}

static void the_trigger_released_first_leaves_the_hold_with_the_firmware(void)
{
    reset();
    key_subscribe(sub0);
    claim_code[0] = 21;
    walk(20, DOWN);
    walk(21, DOWN);
    CHECK(walk(21, UP) == 1);
    CHECK(entry(20) == receiver_firmware());
    CHECK(walk(20, UP) == 0);
    CHECK(entry(20) == 0 && entry(21) == 0);
}

static void a_trigger_pressed_again_while_the_hold_stays_down_is_a_new_claim(void)
{
    reset();
    key_subscribe(sub0);
    claim_code[0] = 21;
    walk(20, DOWN);
    CHECK(walk(21, DOWN) == 1 && walk(21, UP) == 1);
    CHECK(walk(21, DOWN) == 1 && entry(21) == receiver_subscriber(0));
    CHECK(cap.counter[KC_CLAIMED_SUBSCRIBER] == 2);
    CHECK(walk(21, UP) == 1 && walk(20, UP) == 0);
}

static void a_skipped_down_leaves_no_entry_and_its_up_passes(void)
{
    reset();
    CHECK(walk(30, UP) == 0 && entry(30) == 0);
}

static void a_new_down_over_the_entry_of_a_skipped_up_replaces_it_and_is_counted_stale(void)
{
    /* the release of 31 never reached the walk: the next press is a new down because of its flags, not a repeat of the old entry */
    reset();
    walk(31, DOWN);
    CHECK(walk(31, DOWN) == 0);
    CHECK(key_capture_new_down(&cap, 31));
    CHECK(cap.counter[KC_STALE] == 1);
    CHECK(entry(31) == receiver_firmware());
    CHECK(walk(31, UP) == 0 && entry(31) == 0);
}

static void
a_new_down_over_a_stale_routed_entry_goes_to_the_stock_walker_and_a_view_may_take_it(void)
{
    reset();
    walk(32, DOWN);
    key_capture_claim_view(&cap, 32, 0x0505); /* its up is skipped */
    CHECK(walk(32, DOWN) == 0);
    CHECK(nrouted == 0 && cap.counter[KC_STALE] == 1);
    CHECK(key_capture_new_down(&cap, 32));
    key_capture_claim_view(&cap, 32, 0x0606);
    CHECK(entry(32) == receiver_routed(0x0606));
    CHECK(walk(32, UP) == 1 && routed[0][0] == 0x0606 && nrouted == 1);
}

static void a_new_down_over_a_stale_subscriber_entry_is_claimed_again_by_the_subscriber(void)
{
    reset();
    key_subscribe(sub0);
    claim_code[0] = 33;
    walk(33, DOWN); /* its up is skipped */
    CHECK(walk(33, DOWN) == 1);
    CHECK(entry(33) == receiver_subscriber(0));
    CHECK(cap.counter[KC_STALE] == 1 && cap.counter[KC_CLAIMED_SUBSCRIBER] == 2);
}

static void each_outcome_has_its_own_counter(void)
{
    static const uint32_t script[][2] = {{40, DOWN}, {41, DOWN}, {41, REPEAT}, {42, DOWN},
                                         {40, UP},   {41, UP},   {42, UP},     {42, UP}};
    uint32_t consumed = 0, passed = 0;
    reset();
    key_subscribe(sub0);
    claim_code[0] = 41;
    for (unsigned i = 0; i < sizeof script / sizeof script[0]; i++) {
        if (walk(script[i][0], script[i][1]))
            consumed++;
        else
            passed++;
        if (script[i][0] == 42 && script[i][1] == DOWN)
            key_capture_claim_view(&cap, 42,
                                   0x7); /* claimed after the walk, as the stock walker does */
    }
    /* consumed: 41 down, repeat, up and 42's first up; passed: the rest, 42's second up included */
    CHECK(consumed == 4 && passed == 4);
    CHECK(cap.counter[KC_ROUTED] == 1 && cap.counter[KC_CLAIMED_SUBSCRIBER] == 1 &&
          cap.counter[KC_CLAIMED_VIEW] == 1);
    CHECK(cap.counter[KC_ORPHAN] == 0 && cap.counter[KC_STALE] == 0 && cap.counter[KC_MASKED] == 0);
}

typedef struct {
    const char *name;
    void (*run)(void);
} named_case;

#define CASE(f) {#f, f}
static const named_case cases[] = {
    CASE(a_key_nobody_claims_goes_to_the_stock_walker_and_is_clear_after_its_up),
    CASE(a_press_with_the_repeat_flag_is_not_a_new_down_and_keeps_the_entry),
    CASE(a_repeat_whose_down_was_skipped_passes_and_records_nothing),
    CASE(an_up_with_no_entry_passes),
    CASE(a_view_that_takes_a_new_down_receives_its_repeat_and_up_through_route),
    CASE(a_claim_of_another_key_or_after_the_walk_moved_on_changes_nothing),
    CASE(every_subscriber_sees_every_event_and_the_first_claimant_owns_the_key),
    CASE(the_up_of_a_claimed_key_is_consumed_and_a_second_up_passes),
    CASE(the_ups_of_a_hold_and_a_claimed_trigger_follow_their_own_entries_in_every_release_order),
    CASE(an_up_follows_its_own_entry_when_another_key_went_down_after_it),
    CASE(an_up_goes_to_the_view_that_took_its_down_not_to_the_view_that_took_another_key),
    CASE(a_closing_view_gets_a_synthetic_up_for_each_key_it_holds_and_the_real_up_is_consumed_once),
    CASE(an_unload_orphans_the_keys_of_a_view_without_calling_it),
    CASE(a_subscriber_that_went_away_with_the_key_down_has_its_up_consumed_and_counted),
    CASE(a_subscriber_put_in_the_slot_of_the_one_that_left_receives_its_up_uncounted),
    CASE(a_key_index_of_64_or_more_passes_untracked_and_is_counted),
    CASE(the_trig_keys_of_the_syntakt_index_24_to_39_record_and_release_like_any_key),
    CASE(a_routed_key_with_no_route_function_is_consumed_as_an_orphan),
    CASE(the_trigger_of_a_chord_is_consumed_and_the_hold_released_first_goes_to_the_firmware),
    CASE(the_trigger_released_first_leaves_the_hold_with_the_firmware),
    CASE(a_trigger_pressed_again_while_the_hold_stays_down_is_a_new_claim),
    CASE(a_skipped_down_leaves_no_entry_and_its_up_passes),
    CASE(a_new_down_over_the_entry_of_a_skipped_up_replaces_it_and_is_counted_stale),
    CASE(a_new_down_over_a_stale_routed_entry_goes_to_the_stock_walker_and_a_view_may_take_it),
    CASE(a_new_down_over_a_stale_subscriber_entry_is_claimed_again_by_the_subscriber),
    CASE(each_outcome_has_its_own_counter),
};

int main(int argc, char **argv)
{
    const unsigned n = sizeof cases / sizeof cases[0];
    if (argc == 2 && !strcmp(argv[1], "--list")) {
        for (unsigned i = 0; i < n; i++)
            printf("%s\n", cases[i].name);
        return 0;
    }
    for (unsigned i = 0; argc == 2 && i < n; i++) {
        if (strcmp(argv[1], cases[i].name))
            continue;
        cases[i].run();
        if (!failed)
            printf("ok\n");
        return failed;
    }
    printf("unknown case\n");
    return 2;
}
