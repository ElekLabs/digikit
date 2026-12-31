/* The model test of the snapshots: all short sequences of operations and seeded long ones over a fake device (world.c). After each step the invariants of
   src/c/way_back/rules.h are checked by an own look at the device, not by what the module says:
     A, B  outside a request, a knob is written only while it holds what the module wrote, and only with the user's own value under it;
     C     while something is not known, a refusal writes nothing;
     D     after off, YES and NO each knob holds what it would hold with no snapshot, unless the hand moved it;
     E     new content is the user's own from that moment;
     F     no key stays taken when EDIT is over.
   Undisturbed operations succeed. It prints how often each operation and end state occurred, and fails when one never did. */
#undef NDEBUG
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <dk/core/status.h>

#include "subject.h"
#include "world.h"

#define PASSES 6

/* ---- the oracle: what each knob would hold with no snapshot ---- */

typedef struct truth {
    int16_t own[WORLD_KITS][WORLD_TRACKS][WORLD_ITEMS];     /* the user's value */
    int16_t written[WORLD_KITS][WORLD_TRACKS][WORLD_ITEMS]; /* what the module wrote last */
    uint8_t wrote[WORLD_KITS][WORLD_TRACKS][WORLD_ITEMS]; /* and whether that write still counts */
    uint8_t excused[WORLD_KITS][WORLD_TRACKS]
                   [WORLD_ITEMS]; /* its way back may have given way: either end is right */
    int16_t under[WORLD_KITS][WORLD_TRACKS]
                 [WORLD_ITEMS]; /* the user's value from before the module's writes */
} truth;

/* A: the knob holds what the module wrote last. */
static int ours(int k, uint32_t track, uint32_t item);

static truth now, at_save;
static uint8_t requested; /* the snapshot that the running operation asks for, or 0 */
static uint8_t edit_slot; /* of the EDIT the oracle saw begin */
static int edit_kit;
static uint8_t known[WORLD_TRACKS][WORLD_ITEMS]; /* the knobs that the EDIT has met */
static uint32_t seed;

/* ---- what is wrong ---- */

#define FAILURES 40
#define SCRIPT 96

static struct {
    const char *what;
    long count;
    uint32_t seed; /* of the first sequence that failed so, and its operations */
    int ops[SCRIPT], length;
} failures[FAILURES];
static int script[SCRIPT], script_n; /* of the running sequence */
static uint32_t script_seed;
static const char *wanted; /* while a sequence is made shorter: only this counts */
static int found;
static int tracing; /* a sequence is printed step by step: MODEL_TRACE=n for the nth failure */
static const char *trail[200];
static int trail_n;
static int broken_run; /* this sequence has failed: stop it */

static void fail(const char *what)
{
    if (tracing)
        printf("    ^ %s\n", what);
    broken_run = 1;
    if (wanted) {
        found |= !strcmp(wanted, what);
        return;
    }
    for (int i = 0; i < FAILURES; i++) {
        if (!failures[i].what) {
            failures[i].what = what;
            failures[i].seed = script_seed;
            failures[i].length = script_n;
            memcpy(failures[i].ops, script, sizeof script);
        }
        if (!strcmp(failures[i].what, what)) {
            failures[i].count++;
            return;
        }
    }
}

static void on_set(uint32_t item, uint32_t track, int32_t value)
{
    const int k = w.kit;
    const int16_t current = w.live.value[k][track][item];
    const int asked = requested && subject_snapshot_has(requested, item, track, value);
    if (tracing)
        printf("    %s: track %u knob %u = %d, was %d, user's %d\n",
               trail_n ? trail[trail_n - 1] : "", track, item, (int)value, current,
               now.own[k][track][item]);
    if (!asked && value != current && !now.excused[k][track][item]) {
        if (!ours(k, track, item))
            fail("A/B: wrote over a value of the user's own");
        else if (value != now.own[k][track][item] && !edit_slot)
            fail("B: wrote an older value");
    }
    if (!ours(k, track, item))
        now.under[k][track][item] = now.own[k][track][item];
    now.written[k][track][item] = (int16_t)value;
    now.wrote[k][track][item] = value != now.own[k][track][item];
}

static int ours(int k, uint32_t track, uint32_t item)
{
    return now.wrote[k][track][item] && w.live.value[k][track][item] == now.written[k][track][item];
}

/* ---- the user and the firmware ---- */

static uint32_t draw(uint32_t *state, uint32_t n)
{
    *state = *state * 1103515245u + 12345u;
    return (*state >> 8) % n;
}

/* The values that the world makes up, apart from the choice of operations: a sequence that is made shorter meets the same kind of values. */
static uint32_t rnd(uint32_t n)
{
    return draw(&seed, n);
}

/* The user or the firmware gives a knob a value. One that is turned back to what the module wrote is the module's again (A). */
static void mine(int kit, uint32_t track, uint32_t item, int16_t value)
{
    w.live.value[kit][track][item] = value;
    now.own[kit][track][item] = ours(kit, track, item) ? now.under[kit][track][item] : value;
}

/* New content: the module's writes count no more (E). */
static void fresh(int kit, uint32_t track, uint32_t item, int16_t value)
{
    now.wrote[kit][track][item] = 0;
    now.excused[kit][track][item] = 0;
    mine(kit, track, item, value);
}

static int16_t other_value(int16_t value)
{
    return (int16_t)((value + 1 + (int)rnd(100)) % 128);
}

/* EDIT lists the knobs of a track anew: after new content, and when knobs that it knew have gone. */
static void meets(int kit, uint32_t track)
{
    if (edit_slot && kit == edit_kit)
        for (uint32_t i = 1; i < WORLD_ITEMS; i++)
            known[track][i] |= (uint8_t)world_has(kit, i, track);
}

/* New content of a track: most knobs get another value, some happen to keep the one they had, also one that the module wrote. */
static void replace(int kit, uint32_t track)
{
    int changed = 0;
    for (uint32_t item = 1; item < WORLD_ITEMS; item++) {
        int16_t v = w.live.value[kit][track][item];
        if (changed < WORLD_COMMON - 1 || rnd(3))
            v = other_value(v), changed++;
        fresh(kit, track, item, v);
    }
    if (edit_slot && kit == edit_kit)
        memset(known[track], 0, sizeof known[track]);
    meets(kit, track);
}

/* One knob of the selected track that is there, by the hand or by MIDI. */
static void turn(uint32_t pick)
{
    const uint32_t track = (uint32_t)w.selected;
    uint32_t item = 1 + pick;
    if (!world_has(w.kit, item, track))
        item = 1 + pick % WORLD_COMMON;
    const int16_t v = other_value(w.live.value[w.kit][track][item]);
    /* a turn in EDIT belongs to the snapshot: the value under it stays; while it goes into a step it is the user's */
    /* a knob that a module loaded during the EDIT brings is none that EDIT knows */
    const int late = !known[track][item];
    if (edit_slot && w.kit == edit_kit && !w.recording && !late) {
        w.live.value[w.kit][track][item] = v;
        now.under[w.kit][track][item] = now.own[w.kit][track][item];
        now.written[w.kit][track][item] = v;
        now.wrote[w.kit][track][item] = v != now.own[w.kit][track][item];
    } else {
        /* EDIT sees a turn that goes into steps and ends what it holds for the knob */
        if (edit_slot && w.kit == edit_kit && w.recording)
            now.wrote[w.kit][track][item] = 0;
        mine(w.kit, track, item, v);
    }
}

/* ---- operations ---- */

enum op {
    PRESS1,
    PRESS2,
    PRESS3,
    EDIT1,
    EDIT3,
    YES,
    NO,
    PUT_BACK,
    OPEN_PAGE,
    TURN_A,
    TURN_B,
    TURN_C,
    TRACK,
    SOUND_LOAD,
    KIT_LOAD,
    CLEAR,
    COPY,
    PASTE,
    PATTERN,
    QUEUED,
    SAVE,
    LOAD,
    NEW,
    MODULE_OUT,
    MODULE_IN,
    MACHINE,
    BUSY_STORE,
    BAD_STORE,
    BUSY_KNOBS,
    FULL,
    NO_MEMORY,
    POWER_CUT,
    REC_ON,
    REC_OFF,
    TRIG_TURN,
    OPS
};

static const char *const names[OPS] = {
    "set 1",
    "set 2",
    "set 3",
    "edit 1",
    "edit 3",
    "yes",
    "no",
    "put back",
    "open page",
    "turn",
    "turn",
    "turn",
    "track",
    "sound load",
    "kit load",
    "clear",
    "copy",
    "paste",
    "pattern",
    "queued pattern",
    "project save",
    "project load",
    "project new",
    "module unloaded",
    "module loaded",
    "machine changed",
    "busy settings",
    "way back unreadable",
    "busy knobs",
    "project full",
    "no memory",
    "power cut",
    "recording on",
    "recording off",
    "trig held, turn",
};

static long done_count[OPS], refused_count[OPS], nothing_count[OPS], ran_count[OPS];
enum { END_NOTHING_ON, END_ON, END_EDITING, END_BROKE, END_AWAY, ENDS };
static const char *const end_names[ENDS] = {"nothing on", "a snapshot on", "editing",
                                            "an edit broke off", "editing, another pattern"};
static long end_count[ENDS];
static int16_t clip[WORLD_TRACKS][WORLD_ITEMS];
static int clip_full;

static void check_own(const char *what)
{
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++)
            if (world_has(w.kit, item, t) && !now.excused[w.kit][t][item] &&
                w.live.value[w.kit][t][item] != now.own[w.kit][t][item]) {
                if (tracing)
                    printf("    track %u knob %u holds %d, user's %d\n", t, item,
                           w.live.value[w.kit][t][item], now.own[w.kit][t][item]);
                fail(what);
                return;
            }
}

/* A key that wrote has seen which knobs the hand moved: turned back later to what the module wrote, such a knob stays the user's. */
static void let_go(void)
{
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++)
            if (world_has(w.kit, item, t) &&
                w.live.value[w.kit][t][item] != now.written[w.kit][t][item])
                now.wrote[w.kit][t][item] = 0;
}

static void passes(int n)
{
    for (int i = 0; i < n && !broken_run; i++) {
        /* a queued pattern comes after the looks have been at every track of the one that is left */
        if (i == WORLD_TRACKS && w.queued >= 0) {
            w.kit = w.queued;
            w.queued = -1;
        }
        const uint8_t was = subject_editing();
        subject_pass();
        if (was && !subject_editing())
            edit_slot = 0;
    }
}

/* What an answer may be when nothing disturbs the operation. */
static void judge(enum op op, subject_answer a, int disturbed, const world_project *before)
{
    if (a.said == SUBJECT_REFUSED && memcmp(before->value, w.live.value, sizeof before->value))
        fail("C: a refused operation changed a knob");
    if (a.said == SUBJECT_REFUSED) {
        refused_count[op]++;
        if (!disturbed)
            fail(a.status == DK_E_DECL_FULL ? "refused, undisturbed: TOO MANY KNOBS"
                                            : "refused, undisturbed");
    } else if (a.said == SUBJECT_NOTHING) {
        nothing_count[op]++;
    } else {
        done_count[op]++;
    }
}

/* The stored way back of a kit, empty when the project has none. */
static const world_setting *way_back_of(const world_project *project, int kit)
{
    static const world_setting none;
    char key[12];
    snprintf(key, sizeof key, "w%u", 100u + (unsigned)kit);
    for (int i = 0; i < WORLD_KEYS; i++)
        if (!strcmp(project->settings[i].key, key))
            return &project->settings[i];
    return &none;
}

static void project_came(int settings_differ)
{
    /* the runtime loads the module anew when its settings differ, but not while the transport plays */
    if (settings_differ && !w.recording && rnd(2)) {
        subject_unload();
        subject_load();
        edit_slot = 0;
    }
}

static void end_edit(enum op op, subject_answer a)
{
    (void)op;
    if (a.said == SUBJECT_DONE) {
        edit_slot = 0;
        check_own("D: after YES or NO a knob does not hold the user's value");
        /* "the hand turned in this EDIT" ends with it */
        for (uint32_t t = 0; t < WORLD_TRACKS; t++)
            for (uint32_t item = 1; item < WORLD_ITEMS; item++)
                if (world_has(edit_kit, item, t))
                    now.wrote[edit_kit][t][item] = 0;
    }
}

/* A way back holds 48 knobs. When a key needs room, the knobs that are not there give their place up: those are excused. */
static void give_way(uint8_t slot)
{
    int missing = 0, wanted_knobs = 0;
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++) {
            missing += !world_has(w.kit, item, t) && ours(w.kit, t, item);
            wanted_knobs += subject_snapshot_has(slot, item, t, slot == 1 ? 100 : 101);
        }
    if (missing + wanted_knobs <= 48)
        return;
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++)
            if (!world_has(w.kit, item, t) && ours(w.kit, t, item))
                now.excused[w.kit][t][item] = 1;
}

static void apply(enum op op)
{
    const int k = w.kit;
    subject_answer a = {SUBJECT_DONE, 0};
    const int fault = w.busy_store || w.busy_knobs || w.bad_store;
    const int disturbed = fault || w.full || w.no_memory || w.recording;
    trail[trail_n++] = names[op];
    ran_count[op]++;
    static world_project before;
    before = w.live;
    switch (op) {
    case PRESS1:
    case PRESS2:
    case PRESS3: {
        const uint8_t slot = (uint8_t)(op - PRESS1 + 1);
        requested = edit_slot ? 0 : slot;
        if (requested && subject_on() != slot)
            give_way(slot);
        a = subject_press(slot);
        requested = 0;
        if (a.said == SUBJECT_ON || a.said == SUBJECT_OFF)
            let_go();
        judge(op, a, fault || w.full || w.no_memory, &before);
        if (a.said == SUBJECT_OFF)
            check_own("D: after off a knob does not hold the user's value");
        break;
    }
    case EDIT1:
    case EDIT3: {
        const uint8_t slot = op == EDIT1 ? 1 : 3;
        if (edit_slot)
            break;
        requested = slot;
        give_way(slot);
        edit_slot = slot;
        edit_kit = k;
        for (uint32_t t = 0; t < WORLD_TRACKS; t++)
            for (uint32_t i = 1; i < WORLD_ITEMS; i++)
                known[t][i] = (uint8_t)world_has(k, i, t);
        a = subject_edit(slot);
        requested = 0;
        if (a.said != SUBJECT_DONE)
            edit_slot = 0;
        judge(op, a, disturbed, &before);
        break;
    }
    case YES:
    case NO:
        a = op == YES ? subject_yes() : subject_no();
        judge(op, a, fault || w.full || (edit_slot && k != edit_kit), &before);
        end_edit(op, a);
        break;
    case PUT_BACK:
        a = subject_put_back();
        judge(op, a, fault || w.full, &before);
        if (a.said == SUBJECT_DONE)
            let_go();
        if (a.said == SUBJECT_DONE)
            check_own("D: after put back a knob does not hold the user's value");
        break;
    case OPEN_PAGE:
        subject_open();
        break;
    case TURN_A:
    case TURN_B:
    case TURN_C:
        turn(op == TURN_A ? 0 : op == TURN_B ? rnd(WORLD_COMMON) : rnd(WORLD_ITEMS - 1));
        break;
    case TRACK:
        w.selected = (w.selected + 1) % WORLD_TRACKS;
        break;
    case SOUND_LOAD:
        replace(k, (uint32_t)w.selected);
        break;
    case KIT_LOAD:
    case CLEAR:
        for (uint32_t t = 0; t < WORLD_TRACKS; t++)
            replace(k, t);
        break;
    case COPY:
        memcpy(clip, w.live.value[k], sizeof clip);
        clip_full = 1;
        break;
    case PASTE:
        if (!clip_full)
            break;
        for (uint32_t t = 0; t < WORLD_TRACKS; t++) {
            int changed = 0;
            for (uint32_t i = 1; i <= WORLD_COMMON; i++)
                changed += clip[t][i] != w.live.value[k][t][i];
            /* a paste of what is there already changes nothing */
            for (uint32_t i = 1; i < WORLD_ITEMS; i++)
                if (changed >= WORLD_COMMON - 1)
                    fresh(k, t, i, clip[t][i]);
        }
        break;
    case PATTERN:
        w.kit = 1 - w.kit;
        break;
    case QUEUED:
        w.queued = 1 - w.kit;
        break;
    case SAVE:
        w.saved = w.live;
        at_save = now;
        break;
    case LOAD:
    case NEW: {
        const world_project was = w.live;
        if (op == LOAD) {
            w.live = w.saved;
            now = at_save;
        } else {
            memset(w.live.settings, 0, sizeof w.live.settings);
            memset(w.live.machine, 0, sizeof w.live.machine);
            for (int kit = 0; kit < WORLD_KITS; kit++)
                for (uint32_t t = 0; t < WORLD_TRACKS; t++)
                    replace(kit, t);
        }
        /* E: what comes is new content. Where its way back is the one that was there, the module may end it (it saw many knobs change) or keep it */
        for (int kit = 0; kit < WORLD_KITS; kit++)
            if (op == LOAD && way_back_of(&was, kit)->len &&
                !memcmp(way_back_of(&was, kit), way_back_of(&w.live, kit), sizeof(world_setting)))
                for (uint32_t t = 0; t < WORLD_TRACKS; t++)
                    for (uint32_t item = 1; item < WORLD_ITEMS; item++)
                        now.excused[kit][t][item] |=
                            now.wrote[kit][t][item] || (edit_slot && kit == edit_kit);
        /* what EDIT holds is of the project that went, unless the project that came holds the same */
        if (memcmp(way_back_of(&was, edit_kit), way_back_of(&w.live, edit_kit),
                   sizeof(world_setting)))
            edit_slot = 0;
        project_came(memcmp(was.settings, w.live.settings, sizeof was.settings) != 0);
        break;
    }
    case MODULE_OUT:
        w.unloaded = 1;
        break;
    case MODULE_IN:
        w.unloaded = 0;
        break;
    case MACHINE: {
        const uint32_t t = (uint32_t)w.selected;
        const int goes = world_has(k, WORLD_COMMON + 1 + w.live.machine[k][t] * WORLD_OWN, t);
        w.live.machine[k][t] ^= 1;
        if (goes)
            meets(k, t);
        /* the firmware gives the knobs of the new machine their defaults */
        for (uint32_t i = 0; i < WORLD_OWN; i++)
            fresh(k, t, WORLD_COMMON + 1 + w.live.machine[k][t] * WORLD_OWN + i, (int16_t)i);
        break;
    }
    case BUSY_STORE:
        w.busy_store = 2;
        break;
    case BAD_STORE:
        w.bad_store = 2;
        break;
    case BUSY_KNOBS:
        w.busy_knobs = 2;
        break;
    case FULL:
        w.full = 2;
        break;
    case NO_MEMORY:
        w.no_memory = 2;
        break;
    case POWER_CUT:
        /* after a save: the project on the card is what was there */
        subject_unload();
        subject_load();
        edit_slot = 0;
        break;
    case REC_ON:
        w.recording = 1;
        break;
    case REC_OFF:
        w.recording = 0;
        break;
    case TRIG_TURN:
        /* the turn goes into the step: the sound keeps its value */
        w.trig_held = 1;
        passes(PASSES);
        w.trig_held = 0;
        break;
    default:
        break;
    }
}

/* A fault lasts for the one operation after it; its passes run with it too. */
static void step(enum op op)
{
    const int fault_op = op >= BUSY_STORE && op <= NO_MEMORY;
    if (script_n < SCRIPT)
        script[script_n++] = (int)op;
    apply(op);
    if (fault_op)
        return;
    /* a queued change comes while the next operation runs */
    if (op == QUEUED)
        return;
    /* a busy call is one moment; a full project and no memory also meet the passes after the operation */
    w.busy_store = w.bad_store = w.busy_knobs = 0;
    passes(PASSES);
    w.full = w.no_memory = 0;
    if (broken_run)
        return;
    passes(PASSES);
    if (subject_keys_taken() && !subject_editing())
        fail("F: a key stays taken with no EDIT");
    if (subject_editing() && !edit_slot)
        fail("F: EDIT goes on after its project or module went");
}

static void reset(uint32_t with_seed)
{
    static const uint8_t none[1][2] = {{0, 0}};
    subject_unload();
    script_n = 0;
    script_seed = with_seed;
    if (w.blocks)
        fail("memory of the arena is not freed at unload");
    memset(&w, 0, sizeof w);
    seed = with_seed;
    w.queued = -1;
    w.on_set = on_set;
    for (int k = 0; k < WORLD_KITS; k++)
        for (uint32_t t = 0; t < WORLD_TRACKS; t++)
            for (uint32_t i = 1; i < WORLD_ITEMS; i++)
                w.live.value[k][t][i] = (int16_t)((i + t * 3 + (uint32_t)k * 7) % 20);
    memset(&now, 0, sizeof now);
    memcpy(now.own, w.live.value, sizeof now.own);
    edit_slot = 0;
    requested = 0;
    clip_full = 0;
    trail_n = 0;
    broken_run = 0;
    /* 1: machine 0 of track 1 and the common knobs of track 2; 2: machine 1 of track 1, shared common knobs; 3 is empty */
    uint8_t one[48][2], two[48][2];
    int n = 0, m = 0;
    for (uint8_t i = 1; i <= WORLD_COMMON + WORLD_OWN; i++)
        one[n][0] = 0, one[n++][1] = i;
    for (uint8_t i = 1; i <= WORLD_COMMON; i++)
        one[n][0] = 1, one[n++][1] = i;
    for (uint8_t i = 3; i <= WORLD_COMMON; i++)
        two[m][0] = 0, two[m++][1] = i;
    for (uint8_t i = 0; i < WORLD_OWN; i++)
        two[m][0] = 0, two[m++][1] = (uint8_t)(WORLD_COMMON + WORLD_OWN + 1 + i);
    subject_store(1, one, n, 100);
    subject_store(2, two, m, 101);
    subject_store(3, none, 0, 0);
    w.saved = w.live;
    at_save = now;
    subject_load();
}

/* Everything off again: every knob of every kit holds the user's value (D). */
static void finish(void)
{
    if (broken_run)
        return;
    trail[trail_n++] = "all off";
    w.unloaded = 0;
    w.recording = 0;
    w.queued = -1;
    w.busy_store = w.bad_store = w.busy_knobs = w.full = w.no_memory = 0;
    const uint8_t editing = subject_editing();
    end_count[editing           ? (w.kit == edit_kit ? END_EDITING : END_AWAY)
              : subject_broke() ? END_BROKE
              : subject_on()    ? END_ON
                                : END_NOTHING_ON]++;
    if (editing) {
        w.kit = edit_kit;
        passes(PASSES);
        if (subject_editing()) {
            const subject_answer a = subject_no();
            if (a.said != SUBJECT_DONE)
                fail("refused, undisturbed: NO at the end");
            else
                edit_slot = 0;
        }
    }
    for (int k = 0; k < WORLD_KITS && !broken_run; k++) {
        w.kit = k;
        passes(PASSES);
        if (subject_broke()) {
            if (subject_put_back().said != SUBJECT_DONE)
                fail("refused, undisturbed: put back at the end");
        } else if (subject_on()) {
            const uint8_t slot = subject_on();
            if (subject_press(slot).said != SUBJECT_OFF)
                fail("refused, undisturbed: off at the end");
        }
        subject_open();
        passes(PASSES);
        if (!broken_run)
            check_own("D: with all off a knob does not hold the user's value");
    }
}

/* Takes out every operation without which the sequence still fails in the same way, and prints what is left. */
static void shortest(int i)
{
    int ops[SCRIPT], length = failures[i].length;
    memcpy(ops, failures[i].ops, sizeof ops);
    wanted = failures[i].what;
    for (int cut = length - 1; cut >= 0; cut--) {
        reset(failures[i].seed);
        found = 0;
        for (int k = 0; k < length && !broken_run; k++)
            if (k != cut)
                step((enum op)ops[k]);
        finish();
        if (found) {
            memmove(ops + cut, ops + cut + 1, (size_t)(length - cut - 1) * sizeof *ops);
            length--;
        }
    }
    printf("FAIL %6ld  %s |", failures[i].count, failures[i].what);
    for (int k = 0; k < length; k++)
        printf(" %s;", names[ops[k]]);
    printf("\n");
    const char *which = getenv("MODEL_TRACE");
    if (which && atoi(which) == i) {
        tracing = 1;
        reset(failures[i].seed);
        for (int k = 0; k < length && !broken_run; k++)
            step((enum op)ops[k]);
        finish();
        tracing = 0;
    }
}

#define SHORT 3

int main(int argc, char **argv)
{
    const int random_runs = argc > 1 ? atoi(argv[1]) : 6000;
    long sequences = 0, steps = 0;
    /* all sequences of up to SHORT operations, from the start and with a snapshot on */
    for (int start = 0; start < 2; start++) {
        for (long code = 0; code < (long)OPS * OPS * OPS; code++) {
            reset((uint32_t)code + 1u);
            if (start)
                step(PRESS1);
            long c = code;
            for (int i = 0; i < SHORT && !broken_run; i++, c /= OPS, steps++)
                step((enum op)(c % OPS));
            finish();
            sequences++;
        }
    }
    for (int run = 0; run < random_runs; run++) {
        uint32_t choice = 0x2545f491u * (uint32_t)(run + 1);
        reset(0x9e3779b9u * (uint32_t)(run + 1));
        const int length = 8 + (int)draw(&choice, 72);
        for (int i = 0; i < length && !broken_run; i++, steps++) {
            /* the user presses keys and turns knobs more often than anything else */
            const uint32_t r = draw(&choice, 100);
            const enum op op = r < 30   ? (enum op)draw(&choice, TURN_A)
                               : r < 45 ? (enum op)(TURN_A + draw(&choice, 3))
                                        : (enum op)draw(&choice, OPS);
            step(op);
        }
        finish();
        sequences++;
    }
    subject_unload();

    printf("%ld sequences, %ld steps\n", sequences, steps);
    int never = 0;
    for (int op = 0; op < OPS; op++) {
        if (op >= TURN_A - 0 && op != TURN_A && names[op] == names[op - 1])
            continue;
        printf("  %-20s ran %8ld  done %7ld  refused %6ld  nothing %6ld\n", names[op],
               ran_count[op], done_count[op], refused_count[op], nothing_count[op]);
        never += !ran_count[op];
    }
    for (int e = 0; e < ENDS; e++) {
        printf("  end: %-26s %ld\n", end_names[e], end_count[e]);
        never += !end_count[e];
    }
    for (int op = PRESS1; op <= PUT_BACK; op++)
        never += !done_count[op];
    int kinds = 0;
    for (int i = 0; i < FAILURES && failures[i].what; i++, kinds++)
        shortest(i);
    if (never)
        printf("FAIL: %d operations or end states never occurred\n", never);
    return kinds || never;
}
