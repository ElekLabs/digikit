/* Host driver for the lifecycle of digikit/mantra: the module's own C (mantra_module.c, mantra.c, lanes.c, the generators and the generated descriptor header) over fake imports of the SDK. It checks what the module does
 * with the sequencer service and the settings, with no firmware: a lane in the settings makes the module claim its track, the pass event makes it publish the next pass's mask (the
 * generator's, for those settings), a lane taken away releases the track. A UI timer callback runs as the UI module, not as mantra, so the fake service refuses the calls made from one (DK_E_CONTEXT, as the firmware does): the claim must come from the module's own tick. The fake
 * service has the contract of sdk/decl/imports/sequencer.toml: a claim is refused for a track the device lacks or another owner holds, a mask only for an owned track. Aborts on the first failure. */
#undef NDEBUG
#include <assert.h>
#include <stdint.h>
#include <string.h>

#include <dk/core/module.h>
#include <dk/platform/actions.h>
#include <dk/platform/key_bindings.h>

#include "../src/c/generators.h"
#include "../src/c/mantra_page.h"
#include "../src/c/lanes.h"
#include "../src/c/mantra.h"
#include "workbench_descriptor.h"

#define TRACKS 16u

/* ---- the fake service */
static uint32_t owned;
static uint32_t claims;
static uint32_t releases;
static dk_sequencer_pass_fn *pass_fn;
static void *pass_arg;
static uint32_t mask_calls;
static uint32_t mask_track;
static uint32_t mask_pass;
static uint8_t mask_seen[GENERATOR_MASK_BYTES];
static dk_ui_tick_fn *timer_fn;
static void *timer_arg;
/* Whose code runs: 1 while the module's own code runs (init, its tick, its pass callback), 0 in a UI timer callback, which the runtime runs as the UI module. */
static int as_module;
static int owner_other;
/* What the service answers to a length question: the result code and the length (the firmware's rule is the service's, with its own tests). */
static int32_t track_result;
static uint32_t track_steps;
static uint32_t length_asked;
static uint32_t logs;

int32_t dk_ui_open(dk_module_ctx *ctx, dk_ui **out)
{
    (void)ctx;
    *out = (dk_ui *)1;
    return 0;
}
int32_t dk_ui_tick(dk_ui *ui, dk_ui_tick_fn *fn, void *arg, uint32_t period_ms)
{
    (void)ui;
    (void)period_ms;
    timer_fn = fn;
    timer_arg = arg;
    return 0;
}
int32_t dk_workbench_register(dk_module_ctx *ctx, const uint8_t *d, uint32_t n)
{
    (void)ctx;
    (void)d;
    (void)n;
    return 0;
}
uint32_t dk_device_track_count(void)
{
    return TRACKS;
}
int32_t dk_sequencer_open(dk_module_ctx *ctx, dk_sequencer **out)
{
    (void)ctx;
    *out = (dk_sequencer *)1;
    return 0;
}
int32_t dk_sequencer_on_pass(dk_sequencer *seq, dk_sequencer_pass_fn *fn, void *arg)
{
    (void)seq;
    pass_fn = fn;
    pass_arg = arg;
    return 0;
}
void dk_log(uint32_t level, const char *msg, uint32_t value)
{
    (void)level;
    (void)msg;
    (void)value;
    ++logs;
}
int32_t dk_sequencer_track_length(dk_sequencer *seq, uint32_t track, uint32_t *len)
{
    (void)seq;
    (void)track;
    ++length_asked;
    if (track_result == 0)
        *len = track_steps;
    return track_result;
}
int32_t dk_sequencer_shape_claim(dk_sequencer *seq, uint32_t tracks)
{
    (void)seq;
    if (!as_module)
        return DK_E_CONTEXT; /* the module that runs now is not the one `seq` belongs to */
    if (tracks & ~((1u << TRACKS) - 1u))
        return DK_E_RANGE;
    if (owner_other)
        return DK_E_CLAIMED;
    owned |= tracks;
    ++claims;
    return 0;
}
int32_t dk_sequencer_shape_release(dk_sequencer *seq, uint32_t track)
{
    (void)seq;
    if (!as_module)
        return DK_E_CONTEXT;
    owned &= ~(1u << track);
    ++releases;
    return 0;
}
int32_t dk_sequencer_shape_mask(dk_sequencer *seq, uint32_t track, uint32_t pass,
                                const uint8_t *mask)
{
    (void)seq;
    if (!as_module)
        return DK_E_CONTEXT;
    if (!(owned >> track & 1u))
        return DK_E_CLAIMED;
    ++mask_calls;
    mask_track = track;
    mask_pass = pass;
    memcpy(mask_seen, mask, GENERATOR_MASK_BYTES);
    return 0;
}
void mantra_page_init(dk_ui *ui)
{
    (void)ui;
}
void mantra_page_open(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
}

/* ---- the fake settings: the byte store behind the generated accessors of workbench_descriptor.h (the encoding is theirs and has its own checks). */
struct dk_settings {
    struct {
        char key[16];
        uint8_t bytes[4];
        uint32_t len;
        int used;
    } entries[16];
};
static dk_settings settings;
int32_t dk_settings_open(dk_module_ctx *ctx, dk_settings **out)
{
    (void)ctx;
    *out = &settings;
    return 0;
}
int32_t dk_settings_get(dk_settings *s, const char *key, void *out, uint32_t cap)
{
    for (unsigned i = 0; i < 16; ++i) {
        if (s->entries[i].used && strcmp(s->entries[i].key, key) == 0) {
            assert(cap >= s->entries[i].len);
            memcpy(out, s->entries[i].bytes, s->entries[i].len);
            return (int32_t)s->entries[i].len;
        }
    }
    return DK_E_NOT_FOUND;
}
int32_t dk_settings_put(dk_settings *s, const char *key, const void *value, uint32_t len)
{
    assert(len <= 4 && strlen(key) < 16);
    unsigned at = 0;
    while (at < 16 && s->entries[at].used && strcmp(s->entries[at].key, key) != 0)
        ++at;
    assert(at < 16);
    strcpy(s->entries[at].key, key);
    memcpy(s->entries[at].bytes, value, len);
    s->entries[at].len = len;
    s->entries[at].used = 1;
    return 0;
}

static void reset(void)
{
    memset(&settings, 0, sizeof settings);
    track_result = 0;
    track_steps = 16;
    length_asked = 0;
    logs = 0;
    owned = claims = releases = mask_calls = 0;
    timer_fn = 0;
    as_module = 1;
    owner_other = 0;
    pass_fn = 0;
}

static void load(void)
{
    assert(dk_module.init);
    as_module = 1;
    assert(dk_module.init((dk_module_ctx *)1) == DK_OK);
    assert(pass_fn && "the module hears the passes of its tracks");
}

/* The UI task runs the module's tick once each pass (<dk/core/module.h>) and the timers of dk_ui_tick, which run as the UI module. */
static void ui_passes(uint32_t n)
{
    for (uint32_t i = 0; i < n; ++i) {
        if (timer_fn) {
            as_module = 0;
            timer_fn(timer_arg);
            as_module = 1;
        }
        if (dk_module.tick)
            dk_module.tick((dk_module_ctx *)1);
    }
}

static void lane_one(uint32_t track, uint32_t generator, uint32_t density)
{
    assert(wb_setting_track1_put(&settings, (int32_t)track) == DK_OK);
    assert(wb_setting_gen1_put(&settings, (uint8_t)generator) == DK_OK);
    assert(wb_setting_dens1_put(&settings, (int32_t)density) == DK_OK);
}

static void a_lane_in_the_settings_makes_the_module_claim_its_track_without_any_page_or_timer(void)
{
    reset();
    lane_one(1, GENERATOR_GRAVITY, 4);
    load();
    ui_passes(3);
    assert(owned == 1u && "track 0 is owned by the module");
    assert(mantra_driven() == 1u);
}

/* The service's pass event for `track` at `pass`, as the callback is given it (pass << 4 | track). */
static void tell_pass(uint32_t pass, uint32_t track)
{
    pass_fn(pass_arg, pass << 4 | track);
}

static void the_pass_event_publishes_the_generators_mask_for_the_next_pass(void)
{
    reset();
    lane_one(1, GENERATOR_GRAVITY, 4);
    load();
    ui_passes(1);
    const uint32_t pass = 5;
    tell_pass(pass, 0u);
    uint8_t want[GENERATOR_MASK_BYTES];
    const int32_t values[4] = {4, 0, 0, 0};
    generators_mask(generators_find(GENERATOR_GRAVITY), values, pass + 1u, 16, 0, want);
    assert(mask_calls == 1 && mask_track == 0 && mask_pass == pass + 1u);
    assert(memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0);
    /* gravity at density 4 rests steps: the mask is no all-steps mask */
    uint8_t all[GENERATOR_MASK_BYTES];
    memset(all, 0xff, sizeof all);
    assert(memcmp(mask_seen, all, GENERATOR_MASK_BYTES) != 0);
}

static void the_mask_is_made_for_the_length_the_firmware_gives_each_pass(void)
{
    reset();
    lane_one(1, GENERATOR_GRAVITY, 4);
    load();
    ui_passes(1);
    const int32_t values[4] = {4, 0, 0, 0};
    uint8_t want[GENERATOR_MASK_BYTES];
    track_steps = 12;
    tell_pass(5u, 0u);
    generators_mask(generators_find(GENERATOR_GRAVITY), values, 6, 12, 0, want);
    assert(memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0 && "the length of this pass");
    track_steps = 64;
    tell_pass(6u, 0u);
    generators_mask(generators_find(GENERATOR_GRAVITY), values, 7, 64, 0, want);
    assert(memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0 && "read again in the next pass");
    assert(length_asked == 2);
}

static void a_device_without_a_track_length_gets_sixteen_steps(void)
{
    reset();
    lane_one(1, GENERATOR_GRAVITY, 4);
    load();
    ui_passes(1);
    track_result = DK_E_NOT_FOUND;
    track_steps = 40; /* not read: the call failed */
    tell_pass(5u, 0u);
    const int32_t values[4] = {4, 0, 0, 0};
    uint8_t want[GENERATOR_MASK_BYTES];
    generators_mask(generators_find(GENERATOR_GRAVITY), values, 6, 16, 0, want);
    assert(mask_calls == 1 && memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0);
}

static void a_pass_the_service_cannot_measure_now_publishes_nothing_and_asks_again_at_the_next(void)
{
    const int32_t not_now[] = {DK_E_BUSY, DK_E_RANGE};
    for (unsigned i = 0; i < sizeof not_now / sizeof not_now[0]; ++i) {
        reset();
        lane_one(1, GENERATOR_GRAVITY, 4);
        load();
        ui_passes(1);
        track_result = not_now[i];
        tell_pass(5u, 0u);
        assert(mask_calls == 0 && logs == 0 && "no mask, and nothing to log: it is asked again");
        track_result = 0;
        tell_pass(6u, 0u);
        assert(mask_calls == 1 && "the next pass is measured and published");
    }
}

static void a_length_call_refused_for_good_publishes_nothing_and_is_logged_once(void)
{
    reset();
    lane_one(1, GENERATOR_GRAVITY, 4);
    load();
    ui_passes(1);
    track_result = DK_E_CONTRACT;
    tell_pass(5u, 0u);
    tell_pass(6u, 0u);
    tell_pass(7u, 0u);
    assert(mask_calls == 0 && logs == 1);
}

static void a_lane_taken_away_releases_its_track_and_a_lane_added_later_claims_it(void)
{
    reset();
    load();
    ui_passes(2);
    assert(owned == 0 && claims == 0 && "no lane, no claim");
    lane_one(3, GENERATOR_SPIRAL, 2);
    ui_passes(1);
    assert(owned == 1u << 2);
    lane_one(0, GENERATOR_SPIRAL, 2);
    ui_passes(1);
    assert(owned == 0 && releases == 1);
    assert(mantra_driven() == 0);
}

static void a_refused_claim_is_tried_again_in_a_later_pass(void)
{
    reset();
    lane_one(1, GENERATOR_GRAVITY, 4);
    owner_other = 1;
    load();
    ui_passes(2);
    assert(owned == 0);
    owner_other = 0;
    ui_passes(1);
    assert(owned == 1u);
}

int main(void)
{
    a_lane_in_the_settings_makes_the_module_claim_its_track_without_any_page_or_timer();
    the_pass_event_publishes_the_generators_mask_for_the_next_pass();
    the_mask_is_made_for_the_length_the_firmware_gives_each_pass();
    a_device_without_a_track_length_gets_sixteen_steps();
    a_pass_the_service_cannot_measure_now_publishes_nothing_and_asks_again_at_the_next();
    a_length_call_refused_for_good_publishes_nothing_and_is_logged_once();
    a_lane_taken_away_releases_its_track_and_a_lane_added_later_claims_it();
    a_refused_claim_is_tried_again_in_a_later_pass();
    return 0;
}
