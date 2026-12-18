/* Host driver for the stored settings of digikit/mantra (track_settings.c, track_value.c): the format of the value of a track, what a read makes of a value that is missing, short, newer, corrupt or out of range, and the rules of a
 * set (a repeat, a stale revision, an equal value). The byte store behind dk_settings_get and dk_settings_put is the fake of fake-settings.h. Aborts on the first failed check. */
#include "fake-settings.h"

#include "../src/c/generators.h"
#include "../src/c/name_hash.h"
#include "../src/c/track_settings.h"

#define TRACKS 16u

static const dk_generator_info *spiral;
static const dk_generator_info *gravity;

static void begin(void)
{
    fake_settings_reset();
    track_settings_init(&fake_settings, TRACKS);
    spiral = generators_find_name("spiral");
    gravity = generators_find_name("gravity");
    assert(spiral && gravity);
}

static uint32_t put_hash(uint8_t *at, const char *name)
{
    uint32_t h = name_hash(name);
    at[0] = (uint8_t)(h >> 24);
    at[1] = (uint8_t)(h >> 16);
    at[2] = (uint8_t)(h >> 8);
    at[3] = (uint8_t)h;
    return 4;
}

/* A stored value built by hand: the version byte, the flags, the chosen generator, and what the caller appends. */
static uint32_t header(uint8_t *v, uint32_t on, const char *generator)
{
    v[0] = 1;
    v[1] = (uint8_t)on;
    return 2 + put_hash(v + 2, generator);
}

static void expect_off_with_defaults(uint32_t track)
{
    track_setting s;
    track_settings_read(track, &s);
    assert(s.on == 0 && s.generator == &dk_generators[0] && !s.gone);
    for (uint32_t i = 0; i < s.generator->param_count; ++i)
        assert(s.values[i] == s.generator->params[i].default_value);
}

static uint32_t set_ok(uint32_t track, uint32_t on, const dk_generator_info *g,
                       const int32_t *values, uint32_t given)
{
    track_set_result r;
    assert(track_settings_set(track, on, g, values, given, track_settings_track_revision(track),
                              &r) == DK_OK);
    return (uint32_t)r;
}

static void nothing_stored_reads_as_off_with_the_first_generator_and_its_defaults(void)
{
    begin();
    for (uint32_t t = 0; t < TRACKS; ++t)
        expect_off_with_defaults(t);
}

static void
a_set_value_reads_back_and_every_value_written_is_stored_whether_or_not_it_is_the_default(void)
{
    begin();
    const int32_t values[2] = {9, 5};
    assert(set_ok(2, 1, spiral, values, 2) == TRACK_SET_WRITTEN);
    track_setting s;
    track_settings_read(2, &s);
    assert(s.on == 1 && s.generator == spiral && s.values[0] == 9 && s.values[1] == 5);
    uint8_t v[1024];
    assert(fake_settings_bytes("t2", v) ==
           6 + 4 + 1 + 2 * (4 + 1)); /* header, group of 2 values of 1 byte */
    /* the defaults (density 4, offset 0) are values the user wrote: they are stored, so a saved project does not change when a default does */
    const int32_t defaults[2] = {4, 0};
    assert(set_ok(2, 0, gravity, defaults, 2) == TRACK_SET_WRITTEN);
    int32_t n = fake_settings_bytes("t2", v);
    assert(n == 6 + 2 * (5 + 2 * (4 + 1)));
    int32_t stored;
    assert(track_value_param(v, (uint32_t)n, name_hash("gravity"), name_hash("density"), &stored) &&
           stored == 4);
    assert(track_value_param(v, (uint32_t)n, name_hash("gravity"), name_hash("map"), &stored) &&
           stored == 0);
    track_settings_read(2, &s);
    assert(s.on == 0 && s.generator == gravity && s.values[0] == 4 && s.values[1] == 0);
    /* a value never written has no entry and reads as the default: a track that only chose a generator stores no value for it */
    assert(set_ok(6, 1, gravity, 0, 0) == TRACK_SET_WRITTEN);
    n = fake_settings_bytes("t6", v);
    assert(n == 6 + 5);
    assert(!track_value_param(v, (uint32_t)n, name_hash("gravity"), name_hash("density"), &stored));
    /* writing the default of a value that was never stored is a change, and then a repeat */
    const int32_t density[1] = {4};
    assert(set_ok(6, 1, gravity, density, 1) == TRACK_SET_WRITTEN);
    assert(set_ok(6, 1, gravity, density, 1) == TRACK_SET_SAME);
    /* spiral's values are still kept, whichever generator is chosen now: choosing it again, with no values given, shows them */
    assert(set_ok(2, 1, spiral, 0, 0) == TRACK_SET_WRITTEN);
    track_settings_read(2, &s);
    assert(s.generator == spiral && s.values[0] == 9 && s.values[1] == 5);
}

static void a_value_given_in_part_changes_only_the_parameters_it_names(void)
{
    begin();
    const int32_t both[2] = {9, 5};
    set_ok(0, 1, spiral, both, 2);
    const int32_t first[1] = {12};
    assert(set_ok(0, 1, spiral, first, 1) == TRACK_SET_WRITTEN);
    track_setting s;
    track_settings_read(0, &s);
    assert(s.values[0] == 12 && s.values[1] == 5);
}

static void one_value_alone_is_stored_and_the_earlier_ones_stay_unstored(void)
{
    begin();
    uint32_t seen = track_settings_track_revision(0);
    track_set_result r;
    assert(track_settings_set_param(0, 1, spiral, 1, 33, seen, &r) == DK_OK &&
           r == TRACK_SET_WRITTEN);
    uint8_t v[TRACK_VALUE_MAX];
    const int32_t n = dk_settings_get(&fake_settings, "t0", v, sizeof v);
    int32_t got;
    assert(n > 0 &&
           !track_value_param(v, (uint32_t)n, name_hash(spiral->name),
                              generators_param_hash(spiral, 0), &got) &&
           "the first value was not given: it is not stored");
    assert(track_value_param(v, (uint32_t)n, name_hash(spiral->name),
                             generators_param_hash(spiral, 1), &got) &&
           got == generators_param_clamp(spiral, 1, 33));
    seen = track_settings_track_revision(0);
    assert(track_settings_set_param(0, 1, spiral, 1, 33, seen, &r) == DK_OK &&
           r == TRACK_SET_SAME && "a repeat");
    assert(track_settings_set_param(0, 1, spiral, 2, 1, seen, &r) == DK_E_RANGE &&
           "a parameter the generator lacks");
    assert(track_settings_set_param(0, 1, 0, 0, 1, seen, &r) == DK_E_NOT_FOUND);
}

static void
a_generator_and_a_parameter_that_the_module_lacks_are_kept_when_the_value_is_written_again(void)
{
    begin();
    uint8_t v[1024];
    uint32_t n = header(v, 1, "zebra");
    /* zebra: density 3 (a name zebra has and spiral too, but another group) */
    n += put_hash(v + n, "zebra");
    v[n++] = 1;
    n += put_hash(v + n, "stripes");
    v[n++] = 14; /* zigzag of 7 */
    /* spiral: its offset 5 and a parameter it no longer has */
    n += put_hash(v + n, "spiral");
    v[n++] = 2;
    n += put_hash(v + n, "offset");
    v[n++] = 10; /* zigzag of 5 */
    n += put_hash(v + n, "retired");
    v[n++] = 2;
    fake_settings_plant("t3", v, n);
    track_setting s;
    track_settings_read(3, &s);
    assert(s.on == 1 && s.gone == 1 && s.generator == 0 &&
           "the chosen generator is gone: the track plays as programmed");
    /* the user picks spiral and gives it density 8: zebra's group, spiral's offset and its retired parameter stay */
    const int32_t values[1] = {8};
    assert(set_ok(3, 1, spiral, values, 1) == TRACK_SET_WRITTEN);
    track_settings_read(3, &s);
    assert(s.generator == spiral && s.values[0] == 8 && s.values[1] == 5);
    uint8_t after[1024];
    int32_t m = fake_settings_bytes("t3", after);
    assert(m > 0);
    uint8_t zebra[4], retired[4], stripes[4];
    put_hash(zebra, "zebra");
    put_hash(retired, "retired");
    put_hash(stripes, "stripes");
    int found_zebra = 0, found_retired = 0, found_stripes = 0;
    for (int32_t i = 0; i + 4 <= m; ++i) {
        found_zebra |= memcmp(after + i, zebra, 4) == 0;
        found_retired |= memcmp(after + i, retired, 4) == 0;
        found_stripes |= memcmp(after + i, stripes, 4) == 0;
    }
    assert(found_zebra && found_retired && found_stripes);
    /* and the chosen generator is the new one */
    assert(memcmp(after + 2, v + 2, 4) != 0);
}

static void a_value_that_is_missing_short_newer_or_corrupt_reads_as_off(void)
{
    begin();
    uint8_t v[1024];
    /* short */
    fake_settings_plant("t0", v, 0);
    expect_off_with_defaults(0);
    v[0] = 1;
    fake_settings_plant("t1", v, 1);
    expect_off_with_defaults(1);
    uint32_t n = header(v, 1, "spiral");
    fake_settings_plant("t2", v, n - 1); /* the generator cut short */
    expect_off_with_defaults(2);
    /* newer: a version this module does not know, with a body that would be well formed */
    n = header(v, 1, "spiral");
    v[0] = 2;
    fake_settings_plant("t3", v, n);
    expect_off_with_defaults(3);
    /* version 0 is no version */
    v[0] = 0;
    fake_settings_plant("t4", v, n);
    expect_off_with_defaults(4);
    /* corrupt: a group whose parameters run past the end, a varint with no end, bytes after a group that are no group */
    n = header(v, 1, "spiral");
    n += put_hash(v + n, "spiral");
    v[n++] = 2;
    n += put_hash(v + n, "density");
    v[n++] = 8;
    fake_settings_plant("t5", v, n); /* the second parameter is missing */
    expect_off_with_defaults(5);
    n = header(v, 1, "spiral");
    n += put_hash(v + n, "spiral");
    v[n++] = 1;
    n += put_hash(v + n, "density");
    for (uint32_t i = 0; i < 5; ++i)
        v[n++] = 0x80;
    fake_settings_plant("t6", v, n);
    expect_off_with_defaults(6);
    n = header(v, 1, "spiral");
    v[n++] = 7; /* a stray byte */
    fake_settings_plant("t7", v, n);
    expect_off_with_defaults(7);
    /* a value longer than what the module writes is a newer module's: off */
    n = header(v, 1, "spiral");
    while (n < TRACK_VALUE_MAX + 1)
        v[n++] = 0;
    fake_settings_plant("t8", v, n);
    expect_off_with_defaults(8);
    /* the other keys are not read */
    expect_off_with_defaults(9);
}

static void a_write_over_an_unreadable_value_replaces_it(void)
{
    begin();
    uint8_t v[1024] = {9, 9, 9};
    fake_settings_plant("t1", v, 3);
    const int32_t values[1] = {6};
    assert(set_ok(1, 1, gravity, values, 1) == TRACK_SET_WRITTEN);
    track_setting s;
    track_settings_read(1, &s);
    assert(s.on == 1 && s.generator == gravity && s.values[0] == 6);
}

static void values_are_held_to_their_declared_range_when_read_and_when_written(void)
{
    begin();
    uint8_t v[1024];
    uint32_t n = header(v, 1, "gravity");
    n += put_hash(v + n, "gravity");
    v[n++] = 2;
    n += put_hash(v + n, "density");
    v[n++] = 0xfe; /* zigzag of 127 ... continued */
    v[n++] = 0xff;
    v[n++] = 0x7f; /* a large number */
    n += put_hash(v + n, "map");
    v[n++] = 199; /* zigzag of -100: a choice below its first */
    v[n++] = 1;
    fake_settings_plant("t0", v, n);
    track_setting s;
    track_settings_read(0, &s);
    assert(s.values[0] == 128 && "density is held to its maximum");
    assert(s.values[1] == 0 && "a choice is held to its first");
    /* a written value is held too: the stored value is the held one */
    const int32_t wild[2] = {100000, 99};
    assert(set_ok(1, 1, gravity, wild, 2) == TRACK_SET_WRITTEN);
    track_settings_read(1, &s);
    assert(s.values[0] == 128 && s.values[1] == 2);
    /* so asking for the held value again is the same value */
    const int32_t held[2] = {128, 2};
    assert(set_ok(1, 1, gravity, held, 2) == TRACK_SET_SAME);
}

static void repeating_a_set_changes_nothing_and_answers_the_same_whatever_the_revision(void)
{
    begin();
    const int32_t values[2] = {9, 5};
    uint32_t seen = track_settings_track_revision(4);
    track_set_result r;
    assert(track_settings_set(4, 1, spiral, values, 2, seen, &r) == DK_OK &&
           r == TRACK_SET_WRITTEN);
    uint32_t after = track_settings_track_revision(4);
    uint32_t puts = fake_settings.puts;
    assert(after != seen);
    /* the request again (the reply was lost): the track holds exactly that, so it is the same, with the old revision and with the new */
    assert(track_settings_set(4, 1, spiral, values, 2, seen, &r) == DK_OK && r == TRACK_SET_SAME);
    assert(track_settings_set(4, 1, spiral, values, 2, after, &r) == DK_OK && r == TRACK_SET_SAME);
    assert(track_settings_set(4, 1, spiral, values, 2, 0x12345678u, &r) == DK_OK &&
           r == TRACK_SET_SAME);
    assert(fake_settings.puts == puts && track_settings_track_revision(4) == after);
}

static void a_stale_revision_writes_nothing_and_a_current_one_writes(void)
{
    begin();
    uint32_t seen = track_settings_track_revision(0);
    const int32_t a[2] = {9, 5};
    const int32_t b[2] = {10, 6};
    track_set_result r;
    assert(track_settings_set(0, 1, spiral, a, 2, seen, &r) == DK_OK && r == TRACK_SET_WRITTEN);
    uint32_t puts = fake_settings.puts;
    /* the page's view is from before: a different value for the same or another track is turned away */
    assert(track_settings_set(0, 1, spiral, b, 2, seen, &r) == DK_OK && r == TRACK_SET_STALE);
    assert(fake_settings.puts == puts);
    track_setting s;
    track_settings_read(0, &s);
    assert(s.values[0] == 9);
    assert(track_settings_set(0, 1, spiral, b, 2, track_settings_track_revision(0), &r) == DK_OK &&
           r == TRACK_SET_WRITTEN);
}

static void a_change_of_another_track_does_not_make_a_revision_stale(void)
{
    begin();
    const uint32_t seen3 = track_settings_track_revision(3);
    const uint32_t all = track_settings_revision();
    const int32_t a[2] = {9, 5};
    const int32_t b[2] = {10, 6};
    track_set_result r;
    set_ok(5, 1, spiral, a, 2);
    assert(track_settings_track_revision(3) == seen3 && "track 5 is not track 3");
    assert(track_settings_revision() != all && "the revision of all the settings moved");
    assert(track_settings_set(3, 1, spiral, b, 2, seen3, &r) == DK_OK && r == TRACK_SET_WRITTEN);
    assert(track_settings_track_revision(3) != seen3);
    assert(track_settings_track_revision(TRACKS) == 0 && "a track the device lacks has none");
}

static void the_revision_follows_every_way_a_value_can_change(void)
{
    begin();
    uint32_t r0 = track_settings_revision();
    assert(track_settings_revision() == r0 && "reading changes nothing");
    const int32_t values[2] = {9, 5};
    set_ok(1, 1, spiral, values, 2);
    uint32_t r1 = track_settings_revision();
    assert(r1 != r0);
    /* the device or a project switch puts other bytes under a key */
    uint8_t v[1024];
    uint32_t n = header(v, 1, "gravity");
    fake_settings_plant("t7", v, n);
    uint32_t r2 = track_settings_revision();
    assert(r2 != r1);
    n = header(v, 0, "gravity");
    fake_settings_plant("t7", v, n);
    uint32_t r3 = track_settings_revision();
    assert(r3 != r2 && r3 != r1);
    /* a track past the device's own are not part of it */
    fake_settings_plant("t16", v, n);
    assert(track_settings_revision() == r3);
}

static void a_set_that_does_not_name_a_track_or_a_generator_is_refused(void)
{
    begin();
    track_set_result r;
    assert(track_settings_set(TRACKS, 1, spiral, 0, 0, 0, &r) == DK_E_RANGE);
    assert(track_settings_set(0, 1, 0, 0, 0, track_settings_track_revision(0), &r) ==
           DK_E_NOT_FOUND);
    assert(fake_settings.puts == 0);
}

static int holds_group(const uint8_t *v, int32_t n, const char *generator)
{
    uint8_t h[4];
    put_hash(h, generator);
    for (int32_t i = 6; i + 4 <= n; ++i) {
        if (memcmp(v + i, h, 4) == 0)
            return 1;
    }
    return 0;
}

static void a_value_never_grows_past_its_limit_and_the_groups_chosen_longest_ago_go_first(void)
{
    begin();
    /* a value full of other generators' groups, the chosen one first: 6 bytes of header and groups of 5 + 1 * 5 bytes, in the order they were chosen */
    uint8_t v[1024];
    uint32_t n = header(v, 1, "gen0");
    char name[8] = "gen0";
    while (n + 10 <= TRACK_VALUE_MAX) {
        n += put_hash(v + n, name);
        v[n++] = 1;
        n += put_hash(v + n, "p");
        v[n++] = 2;
        ++name[3];
    }
    assert(n <= TRACK_VALUE_MAX);
    fake_settings_plant("t0", v, n);
    const int32_t values[2] = {99, 2};
    assert(set_ok(0, 1, gravity, values, 2) == TRACK_SET_WRITTEN);
    track_setting s;
    track_settings_read(0, &s);
    assert(s.on == 1 && s.generator == gravity && s.values[0] == 99 && s.values[1] == 2);
    uint8_t after[1024];
    int32_t m = fake_settings_bytes("t0", after);
    assert(m > 0 && (uint32_t)m <= TRACK_VALUE_MAX);
    /* the chosen group is first; the groups chosen most recently stay in their order and the last ones are the ones dropped */
    uint8_t first[4];
    put_hash(first, "gravity");
    assert(memcmp(after + 6, first, 4) == 0);
    assert(holds_group(after, m, "gen0") && holds_group(after, m, "gen1"));
    /* 12 groups of 10 bytes were there; the new group of 15 leaves room for 10 of them */
    assert(holds_group(after, m, "gen9") && !holds_group(after, m, "gen:") &&
           "the last two, chosen longest ago, are dropped");
    /* choosing it back brings its group first and keeps the others as far as they fit */
    const int32_t again[2] = {7, 1};
    assert(set_ok(0, 1, spiral, again, 2) == TRACK_SET_WRITTEN);
    m = fake_settings_bytes("t0", after);
    put_hash(first, "spiral");
    assert(memcmp(after + 6, first, 4) == 0 && holds_group(after, m, "gravity"));
    /* the longest value this module writes: both generators with every value written at its largest */
    const int32_t a[2] = {128, 127};
    const int32_t b[2] = {128, 2};
    set_ok(1, 1, spiral, a, 2);
    set_ok(1, 1, gravity, b, 2);
    m = fake_settings_bytes("t1", after);
    assert(m > 0 && (uint32_t)m <= 6u + 2u * (5u + 2u * (4u + 2u)));
}

static void a_track_whose_generator_is_gone_can_be_turned_off_and_on_and_keeps_its_values(void)
{
    begin();
    uint8_t v[1024];
    uint32_t n = header(v, 1, "zebra");
    n += put_hash(v + n, "zebra");
    v[n++] = 1;
    n += put_hash(v + n, "stripes");
    v[n++] = 14;
    fake_settings_plant("t3", v, n);
    track_set_result r;
    uint32_t revision = track_settings_track_revision(3);
    assert(track_settings_set_on(3, 0, revision, &r) == DK_OK && r == TRACK_SET_WRITTEN);
    track_setting s;
    track_settings_read(3, &s);
    assert(s.on == 0 && s.gone == 1 && s.generator == 0);
    uint8_t after[1024];
    assert(fake_settings_bytes("t3", after) == (int32_t)n);
    assert(after[1] == 0 && memcmp(after + 2, v + 2, n - 2) == 0 && "only the flag changed");
    /* a repeat is the same, a stale revision writes nothing, and on again restores the flag */
    assert(track_settings_set_on(3, 0, 0x1234u, &r) == DK_OK && r == TRACK_SET_SAME);
    assert(track_settings_set_on(3, 1, 0x1234u, &r) == DK_OK && r == TRACK_SET_STALE);
    assert(track_settings_set_on(3, 1, track_settings_track_revision(3), &r) == DK_OK &&
           r == TRACK_SET_WRITTEN);
    assert(fake_settings_bytes("t3", after) == (int32_t)n && memcmp(after, v, n) == 0);
    /* a track with nothing readable stored has nothing to turn on */
    assert(track_settings_set_on(4, 1, track_settings_track_revision(4), &r) == DK_E_NOT_FOUND);
    assert(track_settings_set_on(TRACKS, 1, 0, &r) == DK_E_RANGE);
}

int main(void)
{
    nothing_stored_reads_as_off_with_the_first_generator_and_its_defaults();
    a_set_value_reads_back_and_every_value_written_is_stored_whether_or_not_it_is_the_default();
    a_value_given_in_part_changes_only_the_parameters_it_names();
    one_value_alone_is_stored_and_the_earlier_ones_stay_unstored();
    a_generator_and_a_parameter_that_the_module_lacks_are_kept_when_the_value_is_written_again();
    a_value_that_is_missing_short_newer_or_corrupt_reads_as_off();
    a_write_over_an_unreadable_value_replaces_it();
    values_are_held_to_their_declared_range_when_read_and_when_written();
    repeating_a_set_changes_nothing_and_answers_the_same_whatever_the_revision();
    a_stale_revision_writes_nothing_and_a_current_one_writes();
    a_change_of_another_track_does_not_make_a_revision_stale();
    the_revision_follows_every_way_a_value_can_change();
    a_set_that_does_not_name_a_track_or_a_generator_is_refused();
    a_value_never_grows_past_its_limit_and_the_groups_chosen_longest_ago_go_first();
    a_track_whose_generator_is_gone_can_be_turned_off_and_on_and_keeps_its_values();
    return 0;
}
