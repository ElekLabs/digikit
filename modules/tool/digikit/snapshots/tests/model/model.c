/* The model test of the snapshots: all short sequences of operations and seeded long ones over a fake device (world.c). The oracle keeps its own account of what
   the user has: the own value of each knob, what each snapshot holds and which one is on. After each step the invariants of src/c/rules/rules.h are checked by an
   own look at the device:
     A, B  outside a request, a knob is written only while it holds what the module wrote, and only with the user's own value under it;
     C     while something is not known, a refusal writes nothing;
     D     after off, YES and NO each knob holds what it would hold with no snapshot, unless the hand moved it;
     E     a new sound ends EDIT: its track is not written, the turns of the other tracks go back, nothing is saved;
     H     a sound that is written as a whole (a load, paste or clear, with equal or other values) has left what is on: its track is written only for what
           the user asks for after it; a reload is none;
     F     no key stays taken when EDIT is over;
     G     in a full project every off works, and what is refused there changes no knob and says PROJECT FULL.
   MORPH: a knob of A or B is where the position puts it between the two, or between the one and the user's own value; a choice switches at the middle with its
   dead zone; a knob that the hand turned is written no more until MORPH is off; one thing is on in a kit.
   Set, off, EDIT, YES, NO, put back, SET A and B, a move and the off of MORPH and the REMOVE, COPY, PASTE and CLEAR of the page each have their effect stated here. "Nothing happened" passes only where `press`, `finish_edit` and `put_back` name it.
   It prints how often each operation and end state occurred, and fails when one never did. */
#undef NDEBUG
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <dk/core/status.h>

#include "subject.h"
#include "world.h"

#define PASSES 3
#define SLOTS 4 /* the slots 1 to 3 are used */
#define NONE (-1)
#define HOLDS 48 /* the knobs that a snapshot holds */

/* ---- the oracle ---- */

typedef struct truth {
    int16_t own[WORLD_KITS][WORLD_TRACKS][WORLD_ITEMS];     /* the user's value */
    int16_t written[WORLD_KITS][WORLD_TRACKS][WORLD_ITEMS]; /* what the module wrote last */
    uint8_t wrote[WORLD_KITS][WORLD_TRACKS][WORLD_ITEMS]; /* and whether that write still counts */
    uint8_t excused[WORLD_KITS][WORLD_TRACKS]
                   [WORLD_ITEMS]; /* its way back may have given way: either end is right */
    int16_t under[WORLD_KITS][WORLD_TRACKS]
                 [WORLD_ITEMS]; /* the user's value from before the module's writes */
    int16_t snap[SLOTS][WORLD_TRACKS][WORLD_ITEMS]; /* what each snapshot holds, or NONE */
    uint8_t on[WORLD_KITS];                         /* the snapshot that is on, 0 for none */
    uint8_t broke[WORLD_KITS]; /* an EDIT broke off there and a knob still holds its value */
    uint8_t a, b;              /* the ends of MORPH */
    int32_t position;          /* of MORPH, as the project holds it */
    int16_t morphed[WORLD_KITS][WORLD_TRACKS]
                   [WORLD_ITEMS];                        /* what MORPH holds a knob at, or NONE */
    uint8_t left[WORLD_KITS][WORLD_TRACKS][WORLD_ITEMS]; /* turned under MORPH, or replaced */
    uint8_t gone[WORLD_KITS][WORLD_TRACKS]; /* replaced: it has left the snapshot that is on */
} truth;

#define MORPH 17 /* in `on` */
#define END (127 * 256)

/* What the running EDIT must end with. */
typedef struct edit_truth {
    uint8_t slot; /* 0: no EDIT */
    int kit;
    int16_t stored[WORLD_TRACKS][WORLD_ITEMS]; /* what YES saves, or NONE */
    uint8_t turned[WORLD_TRACKS][WORLD_ITEMS]; /* by the hand or MIDI, during this EDIT */
    uint8_t held[WORLD_TRACKS]
                [WORLD_ITEMS]; /* in the way back: a full project takes no other one */
    uint8_t counted[WORLD_TRACKS][WORLD_ITEMS]; /* has a place in the count of the 48 */
    uint8_t maybe[WORLD_TRACKS]
                 [WORLD_ITEMS]; /* came in one operation with more than there was room for */
    uint8_t known[WORLD_TRACKS][WORLD_ITEMS]; /* the knobs that were there at its begin */
    uint32_t sound[WORLD_TRACKS];             /* at its begin */
    uint16_t changed; /* a bit for each track whose sound is new: EDIT must end */
} edit_truth;

static truth now, at_save;
static edit_truth edit;
static uint8_t requested; /* the snapshot that the running operation asks for, or 0 */
static int16_t asked_of_morph[WORLD_TRACKS]
                             [WORLD_ITEMS]; /* what a move of MORPH asks for, or NONE */
static uint32_t seed;

static int ours(int k, uint32_t track, uint32_t item);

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

static uint32_t sound_of(int kit, uint32_t track)
{
    return w.live.name[kit][track] * 4u + w.live.machine[kit][track];
}

static void on_set(uint32_t item, uint32_t track, int32_t value)
{
    const int k = w.kit;
    const int16_t current = w.live.value[k][track][item];
    const int asked = (requested && now.snap[requested][track][item] == value) ||
                      asked_of_morph[track][item] == value;
    if (tracing)
        printf("    %s: track %u knob %u = %d, was %d, user's %d\n",
               trail_n ? trail[trail_n - 1] : "", track, item, (int)value, current,
               now.own[k][track][item]);
    if (edit.slot && k == edit.kit && (edit.changed >> track) & 1u)
        fail("E: wrote to the track with the new sound");
    if (!asked && value != current && !now.excused[k][track][item]) {
        if (!ours(k, track, item))
            fail("A/B: wrote over a value of the user's own");
        else if (value != now.own[k][track][item] && !edit.slot)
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

static int full_project(void)
{
    return w.full || w.packed;
}

/* Whether the way back of `kit` has its 48 places taken: by what we wrote and what EDIT holds. */
static int way_back_full(int kit)
{
    int n = 0;
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t i = 1; i < WORLD_ITEMS; i++)
            n += now.wrote[kit][t][i] || edit.held[t][i];
    return n >= HOLDS;
}

/* EDIT takes the new knobs of one operation while there is room. Of more than that, which ones it takes is not the oracle's to say. */
static void count_new_knobs(void)
{
    int had = 0, came = 0;
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t i = 1; i < WORLD_ITEMS; i++) {
            had += edit.counted[t][i];
            came += !edit.counted[t][i] && edit.stored[t][i] != NONE;
        }
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t i = 1; i < WORLD_ITEMS; i++)
            if (!edit.counted[t][i] && edit.stored[t][i] != NONE) {
                edit.maybe[t][i] = had + came > HOLDS;
                edit.counted[t][i] = 1;
            }
}

/* Whether the way back of `kit` is in two parts: then the project holds the room of all its later writes (G). */
static int two_parts(int kit)
{
    char key[12];
    snprintf(key, sizeof key, "x%u", 100u + (unsigned)kit);
    for (int i = 0; i < WORLD_KEYS; i++)
        if (!strcmp(w.live.settings[i].key, key) ||
            (w.live.settings[i].key[0] == 'y' && !strcmp(w.live.settings[i].key + 1, key + 1)))
            return 1;
    return 0;
}

/* A knob gets a value by the hand or MIDI. In EDIT that is the snapshot's; while it goes into a step it is the user's own. */
static void hand(int kit, uint32_t track, uint32_t item, int16_t value)
{
    /* EDIT sees no change of a knob that is not there now */
    if (!edit.slot || kit != edit.kit || !edit.known[track][item] || !world_has(kit, item, track)) {
        mine(kit, track, item, value);
        return;
    }
    int refused_by_project = full_project() && !edit.held[track][item] && !two_parts(kit);
    /* with the 48 places taken, a knob that is not there gives its place to a new one, also in a full project: then either end is right */
    for (uint32_t t = 0; refused_by_project && way_back_full(kit) && t < WORLD_TRACKS; t++)
        for (uint32_t i = 1; i < WORLD_ITEMS; i++)
            if (!world_has(kit, i, t) && now.wrote[kit][t][i]) {
                now.excused[kit][track][item] = 1;
                refused_by_project = 0;
            }
    if (world_step() || refused_by_project) {
        /* a knob that the project takes no way back for stays the hand's */
        edit.held[track][item] = 0;
        mine(kit, track, item, value);
        return;
    }
    w.live.value[kit][track][item] = value;
    now.under[kit][track][item] = now.own[kit][track][item];
    now.written[kit][track][item] = value;
    now.wrote[kit][track][item] = value != now.own[kit][track][item];
    edit.stored[track][item] = value;
    edit.turned[track][item] = edit.held[track][item] = 1;
}

static int16_t other_value(int16_t value)
{
    return (int16_t)((value + 1 + (int)rnd(100)) % 128);
}

/* One knob of `track` that is there gets another value. */
static void turn(uint32_t track, uint32_t pick)
{
    uint32_t item = 1 + pick;
    if (!world_has(w.kit, item, track))
        item = 1 + pick % WORLD_COMMON;
    hand(w.kit, track, item, other_value(w.live.value[w.kit][track][item]));
}

/* Another value for some knobs of a track, from none to all, with another sound (`name` differs) or the same one. */
static void content(int kit, uint32_t track, uint16_t name, const int16_t *values)
{
    w.live.name[kit][track] = name;
    for (uint32_t item = 1; item < WORLD_ITEMS; item++)
        if (w.live.value[kit][track][item] == values[item])
            continue;
        else if (edit.slot && sound_of(kit, track) == edit.sound[track])
            hand(kit, track, item, values[item]);
        else
            mine(kit, track, item, values[item]);
}

static void new_values(int kit, uint32_t track, uint16_t name)
{
    int16_t values[WORLD_ITEMS];
    const uint32_t some = rnd(5); /* 0: no knob differs, 4: all do */
    for (uint32_t item = 1; item < WORLD_ITEMS; item++)
        values[item] = rnd(4) < some ? other_value(w.live.value[kit][track][item])
                                     : w.live.value[kit][track][item];
    content(kit, track, name, values);
}

static uint16_t other_name(void)
{
    static uint16_t last;
    return ++last ? last : ++last;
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
    BURST,
    TRACK,
    SOUND_LOAD,
    SOUND_RELOAD,
    SOUND_SAME,
    KIT_LOAD,
    KIT_AWAY,
    KIT_AWAY_SAME,
    CLEAR,
    COPY,
    PASTE,
    REMOVE1,
    REMOVE3,
    SNAP_COPY1,
    SNAP_COPY3,
    SNAP_PASTE1,
    SNAP_PASTE3,
    SNAP_CLEAR1,
    SNAP_CLEAR3,
    PATTERN,
    QUEUED,
    SAVE,
    LOAD,
    NEW,
    MODULE_OUT,
    MODULE_IN,
    MACHINE,
    BUSY_PLACE,
    FAIL_SECOND,
    BUSY_STORE,
    BAD_STORE,
    BUSY_KNOBS,
    FAIL_WRITE,
    FULL,
    NO_MEMORY,
    POWER_CUT,
    REC_ON,
    REC_OFF,
    GRID_ON,
    GRID_OFF,
    FILL,
    EMPTY_OUT,
    TRIG_TURN,
    TRIG_CC,
    SET_A1,
    SET_B2,
    SET_B3,
    MORPH_A,
    MORPH_B,
    MORPH_MID,
    MORPH_ANY,
    MORPH_SWEEP,
    MORPH_OFF_OP,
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
    "turn any",
    "turn last",
    "burst",
    "track",
    "sound load",
    "sound reload",
    "sound load same",
    "kit load",
    "kit replaced away",
    "kit same away",
    "clear",
    "copy",
    "paste",
    "remove from 1",
    "remove from 3",
    "copy snapshot 1",
    "copy snapshot 3",
    "paste snapshot 1",
    "paste snapshot 3",
    "clear snapshot 1",
    "clear snapshot 3",
    "pattern",
    "queued pattern",
    "project save",
    "project load",
    "project new",
    "module unloaded",
    "module loaded",
    "machine changed",
    "busy place",
    "a second write fails",
    "busy settings",
    "way back unreadable",
    "busy knobs",
    "a write fails",
    "project full",
    "no memory",
    "power cut",
    "recording on",
    "recording off",
    "grid rec on",
    "grid rec off",
    "project filled",
    "room again",
    "trig held, turn",
    "trig held, MIDI",
    "set A 1",
    "set B 2",
    "set B 3",
    "morph to A",
    "morph to B",
    "morph near the middle",
    "morph anywhere",
    "morph all the time",
    "morph off",
};

static long done_count[OPS], refused_count[OPS], nothing_count[OPS], ran_count[OPS];
enum { END_NOTHING_ON, END_ON, END_EDITING, END_BROKE, END_AWAY, ENDS };
static const char *const end_names[ENDS] = {"nothing on", "a snapshot on", "editing",
                                            "an edit broke off", "editing, another pattern"};
static long end_count[ENDS], overflowed, new_sound_ends;
static int16_t clip[WORLD_TRACKS][WORLD_ITEMS];
static uint16_t clip_name[WORLD_TRACKS];
static int clip_full;
static int16_t copied[WORLD_TRACKS][WORLD_ITEMS]; /* by the COPY of the page */
static int copied_full;
/* The places that each change of the page met, by what they were. */
enum { MET_ON, MET_ON_ELSEWHERE, MET_OFF, MET_EMPTY, MET_ELSEWHERE, METS };
enum { CHANGE_REMOVE, CHANGE_COPY, CHANGE_PASTE, CHANGE_CLEAR, CHANGES };
static const char *const change_names[CHANGES] = {"remove", "copy", "paste", "clear"};
static const char *const met_names[METS] = {
    "a snapshot that is on", "a snapshot that is on in another pattern", "a snapshot that is off",
    "an empty place", "a place that an EDIT holds in another pattern"};
static long met_count[CHANGES][METS], last_knob_count, still_on_count;

/* What the moves of MORPH met: counted in a move that the device carried out, and a refused write under any. */
enum { MOVE_LEFT, MOVE_SWITCHED, MOVE_ONE_END, MOVE_MISSING, MOVE_REFUSED, MOVES };
static const char *const move_names[MOVES] = {
    "a knob left to the user", "a choice that switched", "a knob that A or B has not",
    "a knob that is missing from the track", "a refused write"};
static long move_count[MOVES], move_met[MOVES]; /* of all, and of the move at hand */

/* The sounds that were written as a whole, and the reloads, while something was on in that kit: by whether a knob got another value. */
enum { NEW_SOUND, NEW_KIT, NEW_AWAY, RELOADED, NEW_PROJECT, REPLACES };
static const char *const replace_names[REPLACES] = {"a sound replaced", "a kit replaced",
                                                    "a kit replaced in the background", "a reload",
                                                    "another project"};
static long replace_count[REPLACES][2]; /* 1: equal values */
static long two_part_count;             /* steps that ended with a way back in two parts */

/* In a full project: the offs that worked and what was refused, of a snapshot and of MORPH. */
enum { FULL_SNAPSHOT, FULL_MORPH, FULLS };
static const char *const full_names[FULLS] = {"a snapshot", "MORPH"};
static long full_offs[FULLS], full_refusals[FULLS];

/* Whether the knob may be judged now: it is there, no write of it failed, and no way back gave way for it. */
static int judged(uint32_t track, uint32_t item)
{
    return world_has(w.kit, item, track) && !now.excused[w.kit][track][item] &&
           !(w.failed_item == item && (uint32_t)w.failed_track == track);
}

/* D: each knob of the live kit holds what snapshot `slot` says, else (also with `slot` 0) the user's own value. An excused knob may have kept what we gave it:
   then it is the user's from now. Either way its excuse ends here. */
static void check_knobs(uint8_t slot, const char *what)
{
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++) {
            const int k = w.kit;
            const int16_t held = slot == MORPH             ? now.morphed[k][t][item]
                                 : slot && !now.gone[k][t] ? now.snap[slot][t][item]
                                                           : NONE;
            const int16_t want = held != NONE && !(slot == MORPH && now.left[k][t][item])
                                     ? held
                                     : now.own[k][t][item];
            const int16_t holds = w.live.value[k][t][item];
            if (!world_has(k, item, t) || (w.failed_item == item && (uint32_t)w.failed_track == t))
                continue;
            if (holds != want) {
                if (!now.excused[k][t][item] || holds != now.written[k][t][item]) {
                    if (tracing)
                        printf("    track %u knob %u holds %d, not %d\n", t, item, holds, want);
                    fail(what);
                    return;
                }
                now.own[k][t][item] = holds;
                now.wrote[k][t][item] = 0;
            }
            now.excused[k][t][item] = 0;
        }
}

/* Whether snapshot `slot` has a knob at all, and one that is there now. */
static int has_knobs(uint8_t slot, int there)
{
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++)
            if (now.snap[slot][t][item] != NONE && (!there || world_has(w.kit, item, t)))
                return 1;
    return 0;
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

/* What is on now applies to the sounds as they are. */
static void take_all(int k)
{
    memset(now.gone[k], 0, sizeof now.gone[k]);
}

static int on_in(int k)
{
    return now.on[k] || (edit.slot && edit.kit == k);
}

/* A sound of `track` as it is about to be written: `same` gives the one that is there. */
static void new_sound(int kit, uint32_t track, int same, int16_t *values)
{
    const uint32_t some = same ? 0 : rnd(5); /* 0: no knob differs, 4: all do */
    for (uint32_t item = 0; item < WORLD_ITEMS; item++)
        values[item] = item && rnd(4) < some ? other_value(w.live.value[kit][track][item])
                                             : w.live.value[kit][track][item];
}

/* The firmware writes the sounds of `tracks` of kit `k` as a whole (H): what they hold is the user's, they have left what was on, and the service marks them. */
static void replace(int k, uint32_t tracks, int16_t values[WORLD_TRACKS][WORLD_ITEMS],
                    const uint16_t *name, int kind)
{
    int equal = 1;
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t i = 1; (tracks >> t) & 1u && i < WORLD_ITEMS; i++)
            equal &= values[t][i] == w.live.value[k][t][i];
    replace_count[kind][equal] += on_in(k);
    for (uint32_t t = 0; t < WORLD_TRACKS; t++) {
        if (!((tracks >> t) & 1u))
            continue;
        w.live.name[k][t] = name[t];
        now.gone[k][t] = 1;
        for (uint32_t i = 1; i < WORLD_ITEMS; i++) {
            if (now.on[k] == MORPH && now.morphed[k][t][i] != NONE)
                now.left[k][t][i] = 1;
            w.live.value[k][t][i] = now.own[k][t][i] = values[t][i];
            now.wrote[k][t][i] = now.excused[k][t][i] = 0;
        }
    }
    w.replaced[k] |= tracks;
    now.broke[k] = 0;
    /* a snapshot whose way back held these tracks alone is not on any more */
    if (now.on[k] && now.on[k] != MORPH &&
        !subject_way_back_keeps(100u + (uint32_t)k, w.replaced[k]))
        now.on[k] = 0;
    if (edit.slot && k == edit.kit && w.kit == k)
        edit.changed |= (uint16_t)tracks;
}

/* A whole kit: other sounds, or the same ones (`same`). */
static void replace_kit(int k, int same, int kind)
{
    int16_t values[WORLD_TRACKS][WORLD_ITEMS];
    uint16_t name[WORLD_TRACKS];
    for (uint32_t t = 0; t < WORLD_TRACKS; t++) {
        new_sound(k, t, same, values[t]);
        name[t] = same ? w.live.name[k][t] : other_name();
    }
    replace(k, (1u << WORLD_TRACKS) - 1u, values, name, kind);
}

static void replace_track(uint32_t track, int same)
{
    int16_t values[WORLD_TRACKS][WORLD_ITEMS];
    uint16_t name[WORLD_TRACKS];
    new_sound(w.kit, track, same, values[track]);
    name[track] = same ? w.live.name[w.kit][track] : other_name();
    replace(w.kit, 1u << track, values, name, NEW_SOUND);
}

static int replaces(enum op op)
{
    return op == SOUND_LOAD || op == SOUND_SAME || op == KIT_LOAD || op == KIT_AWAY ||
           op == KIT_AWAY_SAME || op == CLEAR || op == PASTE;
}

/* Whether a track that has not left what is on has a knob of the snapshot that is there. */
static int has_knobs_left(uint8_t slot)
{
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS && !now.gone[w.kit][t]; item++)
            if (now.snap[slot][t][item] != NONE && world_has(w.kit, item, t))
                return 1;
    return 0;
}

/* The snapshot as the module has saved it is what the oracle holds for it. */
static void check_stored(uint8_t slot, const char *what)
{
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++) {
            int16_t value = NONE;
            if (!subject_snapshot_value(slot, item, t, &value))
                value = NONE;
            if (value != now.snap[slot][t][item]) {
                if (tracing)
                    printf("    snapshot %u, track %u knob %u: saved %d, not %d\n", slot, t, item,
                           value, now.snap[slot][t][item]);
                fail(what);
                return;
            }
        }
}

/* The end of an EDIT by YES, NO or a new sound. A turn that EDIT could not take (the 49th knob, a full project) stays the hand's. */
static void end_edit(int save, const char *what)
{
    /* a queued pattern may have come since */
    const int live = w.kit;
    w.kit = edit.kit;
    int in = 0, kept = 0, dropped = 0;
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++)
            in += edit.stored[t][item] != NONE;
    const int over = in > HOLDS ? in - HOLDS : 0;
    overflowed += over > 0;
    const int saves = save && in;
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++) {
            int16_t value = NONE;
            if (saves && !subject_snapshot_value(edit.slot, item, t, &value))
                value = NONE;
            const int16_t want = edit.stored[t][item];
            /* a knob turned away and back between two looks was never seen as turned */
            const int unseen = want == now.own[w.kit][t][item];
            const int may_miss = edit.maybe[t][item] || unseen || now.excused[w.kit][t][item];
            const int missed = saves && value == NONE && want != NONE && may_miss;
            dropped += missed && !unseen;
            if (saves && value != want && !missed) {
                if (tracing)
                    printf("    track %u knob %u: saved %d, turned %d\n", t, item, value, want);
                fail("YES: the snapshot is not what was turned");
            }
            if (edit.turned[t][item] && !((edit.changed >> t) & 1u) && judged(t, item) &&
                w.live.value[w.kit][t][item] != now.own[w.kit][t][item] &&
                w.live.value[w.kit][t][item] == now.written[w.kit][t][item]) {
                now.own[w.kit][t][item] = w.live.value[w.kit][t][item];
                kept++;
                if (!edit.maybe[t][item])
                    fail("D: a turn of the EDIT did not go back");
            }
            /* a knob there was no room for, not there to be read, may be either end: refused, or waiting to go back */
            if (edit.maybe[t][item] && !world_has(w.kit, item, t))
                now.excused[w.kit][t][item] = 1;
            if (saves)
                now.snap[edit.slot][t][item] = missed ? NONE : want;
        }
    if (kept > over || dropped > over)
        fail("D: more knobs than there was no room for stayed or were dropped");
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++) {
            if ((edit.changed >> t) & 1u)
                now.own[edit.kit][t][item] = w.live.value[edit.kit][t][item];
            /* "the hand turned in this EDIT" ends with it, but a knob that did not take its value back (it failed, or is not there) is still the module's */
            if (((edit.changed >> t) & 1u) ||
                (world_has(edit.kit, item, t) &&
                 !(w.failed_item == item && (uint32_t)w.failed_track == t)))
                now.wrote[edit.kit][t][item] = 0;
        }
    check_knobs(0, what);
    check_stored(edit.slot, save ? "YES: another knob is in the snapshot"
                                 : "NO or a new sound: the snapshot changed");
    edit.slot = 0;
    w.kit = live;
}

/* What an EDIT that does not end leaves in `to`, the oracle of now or of a project that is saved during it: its way back, which the page offers to put back. */
static void broken(truth *to)
{
    const int k = edit.kit;
    to->on[k] = 0;
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++) {
            /* which knobs EDIT had no room for is not the oracle's to say */
            if (edit.maybe[t][item])
                to->excused[k][t][item] = 1;
            else if (world_has(k, item, t) && !now.excused[k][t][item] &&
                     w.live.value[k][t][item] != now.own[k][t][item])
                to->broke[k] = 1;
        }
}

static void break_off(void)
{
    if (edit.slot)
        broken(&now);
    edit.slot = 0;
}

/* After an operation: does a new sound end the EDIT? */
static void look_for_new_sounds(void)
{
    if (!edit.slot || w.kit != edit.kit)
        return;
    edit.changed |= (uint16_t)w.replaced[edit.kit];
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        if (sound_of(edit.kit, t) != edit.sound[t])
            edit.changed |= (uint16_t)(1u << t);
}

static void passes(int n)
{
    for (int i = 0; i < n && !broken_run; i++) {
        /* a queued pattern comes after the looks have been at every track of the one that is left */
        if (i == WORLD_TRACKS && w.queued >= 0) {
            w.kit = w.queued;
            w.queued = -1;
            look_for_new_sounds();
        }
        subject_pass();
        /* with no snapshot on, the timer puts back what waits and lets go what the hand has moved; so does EDIT while a turn goes into a step */
        if ((!edit.slot && !subject_on() && !subject_broke()) ||
            (edit.slot && w.kit == edit.kit && world_step()))
            let_go();
    }
}

/* The answer to a key: a refusal only when something disturbs, and then no knob has changed (C). Counts it. */
static int refused(enum op op, subject_answer a, int disturbed, const world_project *before)
{
    if (a.said == SUBJECT_NOTHING) {
        nothing_count[op]++;
        return 0;
    }
    if (a.said != SUBJECT_REFUSED) {
        done_count[op]++;
        return 0;
    }
    refused_count[op]++;
    if (memcmp(before->value, w.live.value, sizeof before->value))
        fail("C: a refused operation changed a knob");
    for (int i = 0; i < WORLD_KEYS; i++)
        if (w.live.settings[i].key[0] == 's' &&
            memcmp(&before->settings[i], &w.live.settings[i], sizeof before->settings[i]))
            fail("C: a refused operation changed a place");
    if (!disturbed)
        fail(a.status == DK_E_DECL_FULL ? "refused, undisturbed: TOO MANY KNOBS"
                                        : "refused, undisturbed");
    return 1;
}

/* A way back holds 48 knobs. When a key needs room, the knobs that are not there give their place up: those are excused. */
static void give_way(uint8_t slot)
{
    int missing = 0, wanted_knobs = 0;
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++) {
            /* the way back holds a knob that is not there, whatever value it has meanwhile */
            missing += !world_has(w.kit, item, t) && now.wrote[w.kit][t][item];
            wanted_knobs += now.snap[slot][t][item] != NONE;
        }
    if (missing + wanted_knobs <= HOLDS)
        return;
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++)
            if (!world_has(w.kit, item, t) && now.wrote[w.kit][t][item])
                now.excused[w.kit][t][item] = 1;
}

/* Set or off. Nothing happens during EDIT, and for an empty snapshot that is not on. A full project disturbs only the set (G). */
static void press(enum op op, uint8_t slot, int disturbed, const world_project *before)
{
    const int k = w.kit;
    const int off = now.on[k] == slot;
    disturbed |= !off && full_project();
    requested = edit.slot || off ? 0 : slot;
    if (requested)
        give_way(slot);
    const subject_answer a = subject_press(slot);
    requested = 0;
    if (refused(op, a, disturbed, before)) {
        full_refusals[FULL_SNAPSHOT] += full_project() && a.status == DK_E_SET_FULL;
        return;
    }
    full_offs[FULL_SNAPSHOT] += full_project() && a.said == SUBJECT_OFF;
    if (edit.slot || (!off && !has_knobs(slot, 0))) {
        if (a.said != SUBJECT_NOTHING)
            fail("a key that has nothing to do did something");
        return;
    }
    if (a.said == SUBJECT_NOTHING) {
        fail("nothing happened at a snapshot's key");
        return;
    }
    let_go();
    now.broke[k] = 0;
    /* a snapshot with no knob that is there counts as neither on nor off */
    if (off ? a.said != SUBJECT_OFF : a.said != SUBJECT_ON && has_knobs(slot, 1))
        fail(off ? "the key of the snapshot that is on did not put it off"
                 : "the key of a snapshot did not set it");
    now.on[k] = a.said == SUBJECT_ON && has_knobs(slot, 1) ? slot : 0;
    take_all(k);
    check_knobs(now.on[k], off ? "D: after off a knob does not hold the user's value"
                               : "set: a knob does not hold the snapshot's or the user's value");
}

static void begin_edit(enum op op, uint8_t slot, int disturbed, const world_project *before)
{
    const int k = w.kit;
    if (edit.slot)
        return;
    requested = slot;
    give_way(slot);
    memset(&edit, 0, sizeof edit);
    edit.slot = slot;
    edit.kit = k;
    for (uint32_t t = 0; t < WORLD_TRACKS; t++) {
        edit.sound[t] = sound_of(k, t);
        for (uint32_t i = 1; i < WORLD_ITEMS; i++)
            edit.known[t][i] = (uint8_t)world_has(k, i, t);
    }
    memcpy(edit.stored, now.snap[slot], sizeof edit.stored);
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t i = 1; i < WORLD_ITEMS; i++)
            edit.held[t][i] = now.snap[slot][t][i] != NONE && world_has(k, i, t);
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t i = 1; i < WORLD_ITEMS; i++)
            edit.counted[t][i] = now.snap[slot][t][i] != NONE;
    const subject_answer a = subject_edit(slot);
    requested = 0;
    if (refused(op, a, disturbed, before)) {
        edit.slot = 0;
        return;
    }
    if (a.said != SUBJECT_DONE)
        fail("nothing happened at EDIT");
    let_go();
    /* a knob whose put back failed stays in the way back */
    if (w.failed_item)
        edit.held[w.failed_track][w.failed_item] = 1;
    now.on[k] = now.broke[k] = 0;
    take_all(k);
    check_knobs(slot, "EDIT: a knob does not hold the snapshot's or the user's value");
}

static void saved_and_goes_on(enum op op, int may, const world_project *before);

/* YES or NO. Nothing happens with no EDIT and in another pattern than its own. */
static void finish_edit(enum op op, int disturbed, const world_project *before)
{
    const int runs = edit.slot && w.kit == edit.kit;
    const subject_answer a = op == YES ? subject_yes() : subject_no();
    if (a.said == SUBJECT_STILL_ON) {
        saved_and_goes_on(op, runs && disturbed, before);
        return;
    }
    if (refused(op, a, disturbed, before))
        return;
    if (runs && edit.changed) {
        /* the look of the key sees the new sound first: EDIT ends there */
        if (a.said != SUBJECT_NOTHING)
            fail("E: YES or NO saved or cancelled over a new sound");
    } else if (!runs) {
        if (a.said != SUBJECT_NOTHING)
            fail("YES or NO did something with no EDIT in this pattern");
    } else if (a.said != SUBJECT_DONE) {
        fail("nothing happened at YES or NO");
    } else {
        end_edit(op == YES, "D: after YES or NO a knob does not hold the user's value");
    }
}

/* YES on the page after a break. Nothing happens during EDIT and when no EDIT broke off. */
static void put_back(enum op op, int disturbed, const world_project *before)
{
    const int k = w.kit;
    const subject_answer a = subject_put_back();
    if (refused(op, a, disturbed, before))
        return;
    if (a.said == SUBJECT_NOTHING) {
        if (!edit.slot && now.broke[k])
            fail("nothing happened at put back");
        return;
    }
    let_go();
    now.broke[k] = now.on[k] = 0;
    take_all(k);
    check_knobs(0, "D: after put back a knob does not hold the user's value");
}

/* What the place is that a change of the page meets. An EDIT that runs, or one that broke off, in another pattern holds its place. */
static int met(uint8_t slot)
{
    const int other = 1 - w.kit;
    if ((edit.slot == slot && edit.kit != w.kit) || now.broke[other] == slot)
        return MET_ELSEWHERE;
    if (!has_knobs(slot, 0))
        return MET_EMPTY;
    return now.on[w.kit] == slot ? MET_ON : now.on[other] == slot ? MET_ON_ELSEWHERE : MET_OFF;
}

/* No knob has another value than `before`, but `but` of `track` when it is given. */
static void unchanged(const world_project *before, uint32_t track, uint32_t but, const char *what)
{
    for (int k = 0; k < WORLD_KITS; k++)
        for (uint32_t t = 0; t < WORLD_TRACKS; t++)
            for (uint32_t i = 1; i < WORLD_ITEMS; i++)
                if (!(k == w.kit && t == track && i == but) &&
                    before->value[k][t][i] != w.live.value[k][t][i])
                    fail(what);
}

static long saved_in_edit;

/* YES saved the snapshot and the way back took no write: no knob moved, and EDIT goes on. */
static void saved_and_goes_on(enum op op, int may, const world_project *before)
{
    done_count[op]++;
    saved_in_edit++;
    if (!may || op != YES)
        fail("SAVED, YES AGAIN with nothing that could cause it");
    unchanged(before, 0, 0, "SAVED, YES AGAIN changed a knob");
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t item = 1; item < WORLD_ITEMS; item++) {
            int16_t value = NONE;
            if (!subject_snapshot_value(edit.slot, item, t, &value))
                value = NONE;
            const int may_miss = edit.maybe[t][item] ||
                                 edit.stored[t][item] == now.own[w.kit][t][item] ||
                                 now.excused[w.kit][t][item];
            if (value != edit.stored[t][item] && !(value == NONE && may_miss))
                fail("SAVED, YES AGAIN: the snapshot is not what was turned");
            now.snap[edit.slot][t][item] = value;
        }
}

/* The snapshot that is on in the live kit is off now: every knob holds the user's value. */
static void is_off(void)
{
    let_go();
    now.on[w.kit] = 0;
    take_all(w.kit);
    check_knobs(0, "D: after the off of a change a knob does not hold the user's value");
}

/* Whether the knobs of the live kit hang on snapshot `slot`: it is on, or MORPH is and it is an end. */
static int hangs(uint8_t slot)
{
    const uint8_t on = now.on[w.kit];
    return on == slot || (on == MORPH && (now.a == slot || now.b == slot));
}

/* REMOVE of one knob that the snapshot holds. */
static void remove_knob(enum op op, uint8_t slot, int disturbed, const world_project *before)
{
    const int k = w.kit;
    uint32_t held[WORLD_TRACKS * WORLD_ITEMS][2], count = 0;
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t i = 1; i < WORLD_ITEMS; i++)
            if (now.snap[slot][t][i] != NONE)
                held[count][0] = t, held[count++][1] = i;
    const int was = met(slot);
    /* few knobs: the last one is met often */
    const uint32_t pick = count ? rnd(count) : 0;
    const uint32_t t = count ? held[pick][0] : 0, item = count ? held[pick][1] : 1;
    const int on = hangs(slot), morphs = on && now.on[k] == MORPH, last = count == 1;
    const subject_answer a = subject_remove(slot, item, t);
    if (refused(op, a, disturbed, before))
        return;
    if (edit.slot || !count) {
        if (a.said != SUBJECT_NOTHING)
            fail("REMOVE with nothing to remove did something");
        unchanged(before, 0, 0, "REMOVE with nothing to remove changed a knob");
        return;
    }
    /* the place changed and the way back took no write: only for a snapshot that is on, and no knob moves */
    const int stays = a.said == SUBJECT_STILL_ON;
    if (stays && (!disturbed || !on))
        fail("STILL ON with nothing that could cause it");
    if (a.said != SUBJECT_DONE && !stays) {
        fail("nothing happened at REMOVE");
        return;
    }
    still_on_count += stays;
    met_count[CHANGE_REMOVE][was]++;
    now.snap[slot][t][item] = NONE;
    last_knob_count += last;
    if (stays) {
        unchanged(before, 0, 0, "STILL ON changed a knob");
    } else if (on && (last || morphs)) {
        is_off();
    } else if (on) {
        /* that knob alone goes back */
        if (judged(t, item) && w.live.value[k][t][item] != now.own[k][t][item])
            fail("D: a removed knob does not hold the user's value");
        unchanged(before, t, item, "REMOVE changed another knob");
        if (world_has(k, item, t) && !(w.failed_item == item && (uint32_t)w.failed_track == t))
            now.wrote[k][t][item] = 0;
        /* with no knob left that is there, the way back may be empty: then it is off */
        if (subject_on() != slot) {
            if (has_knobs_left(slot))
                fail("REMOVE of one knob put the snapshot off");
            now.on[k] = 0;
        }
    } else {
        unchanged(before, 0, 0, "REMOVE from a snapshot that is off changed a knob");
    }
    check_stored(slot, "REMOVE: the snapshot does not hold the other knobs");
}

/* COPY, PASTE or CLEAR of a place on the page. */
static void change_place(enum op op, int change, uint8_t slot, int disturbed,
                         const world_project *before)
{
    const int on = hangs(slot);
    const int nothing = edit.slot || (change == CHANGE_PASTE ? !copied_full : !has_knobs(slot, 0));
    const int was = met(slot);
    const subject_answer a = change == CHANGE_COPY    ? subject_copy(slot)
                             : change == CHANGE_PASTE ? subject_paste(slot)
                                                      : subject_clear(slot);
    if (refused(op, a, disturbed, before))
        return;
    if (nothing) {
        if (a.said != SUBJECT_NOTHING)
            fail("a change of the page with nothing to do did something");
        unchanged(before, 0, 0, "a change of the page with nothing to do changed a knob");
        return;
    }
    const int stays = a.said == SUBJECT_STILL_ON;
    if (stays && (!disturbed || !on || change == CHANGE_COPY))
        fail("STILL ON with nothing that could cause it");
    if (a.said != SUBJECT_DONE && !stays) {
        fail("nothing happened at COPY, PASTE or CLEAR");
        return;
    }
    still_on_count += stays;
    met_count[change][was]++;
    if (change == CHANGE_COPY) {
        memcpy(copied, now.snap[slot], sizeof copied);
        copied_full = 1;
        unchanged(before, 0, 0, "COPY changed a knob");
    } else {
        if (change == CHANGE_PASTE)
            memcpy(now.snap[slot], copied, sizeof copied);
        else
            memset(now.snap[slot], 0xff, sizeof now.snap[slot]);
        if (on && !stays)
            is_off();
        else
            unchanged(before, 0, 0, "a change of a snapshot that is off changed a knob");
    }
    check_stored(slot, change == CHANGE_COPY    ? "COPY changed the snapshot"
                       : change == CHANGE_PASTE ? "PASTE: the place does not hold what was copied"
                                                : "CLEAR: the place is not empty");
}

/* What a move to `position` writes in the live kit, into `to`: the truth of now with the move done. */
static void morph_effect(truth *to, int32_t position)
{
    const int k = w.kit;
    const int morphing = now.on[k] == MORPH;
    int holds = 0;
    memset(move_met, 0, sizeof move_met);
    for (uint32_t t = 0; t < WORLD_TRACKS; t++)
        for (uint32_t i = 1; i < WORLD_ITEMS; i++) {
            const int16_t current = w.live.value[k][t][i],
                          held = morphing ? now.morphed[k][t][i] : NONE;
            const int16_t a = now.snap[now.a][t][i], b = now.snap[now.b][t][i];
            if (morphing && now.left[k][t][i]) {
                holds = 1;
                continue;
            }
            if (!world_has(k, i, t)) {
                move_met[MOVE_MISSING] += a != NONE || b != NONE || held != NONE;
                /* a knob that is not there keeps its way back, that of a snapshot too */
                if (held == NONE && now.wrote[k][t][i])
                    to->morphed[k][t][i] = now.written[k][t][i];
                holds |= held != NONE || now.wrote[k][t][i];
                continue;
            }
            if (a == NONE && b == NONE) {
                to->morphed[k][t][i] = NONE;
                if (ours(k, t, i))
                    to->wrote[k][t][i] = 0;
                continue;
            }
            if (held != NONE && current != held) {
                to->left[k][t][i] = 1;
                to->wrote[k][t][i] = 0;
                move_met[MOVE_LEFT]++;
                holds = 1;
                continue;
            }
            const int16_t own = now.own[k][t][i];
            const int16_t from = a != NONE ? a : own, onto = b != NONE ? b : own;
            int16_t want;
            if (world_choice(i)) {
                const int was = held == NONE || from == onto ? -1
                                : held == onto               ? 1
                                : held == from               ? 0
                                                             : -1;
                const int32_t turns = was < 0 ? 64 * 256 : was ? 62 * 256 : 66 * 256;
                want = position >= turns ? onto : from;
            } else {
                const double at = from + (double)(onto - from) * position / END;
                want = (int16_t)(at < 0 ? at - 0.5 : at + 0.5);
            }
            holds = 1;
            move_met[MOVE_SWITCHED] += world_choice(i) && held != NONE && want != held;
            move_met[MOVE_ONE_END] += a == NONE || b == NONE;
            to->morphed[k][t][i] = want;
            to->written[k][t][i] = want;
            to->wrote[k][t][i] = want != own;
            to->under[k][t][i] = own;
            if (want != current)
                asked_of_morph[t][i] = want;
        }
    to->on[k] = holds ? MORPH : 0;
    to->broke[k] = 0;
    to->position = position;
}

/* Whether a snapshot has a knob at all. */
static int has_ends(void)
{
    return now.a && now.b && (has_knobs(now.a, 0) || has_knobs(now.b, 0));
}

static void morph_to(enum op op, int32_t position, int disturbed, const world_project *before)
{
    static truth moved;
    const int k = w.kit;
    const int nothing = edit.slot || position == now.position || !has_ends();
    moved = now;
    memset(asked_of_morph, 0xff, sizeof asked_of_morph);
    if (!nothing)
        morph_effect(&moved, position);
    const subject_answer a = subject_morph(position);
    memset(asked_of_morph, 0xff, sizeof asked_of_morph);
    if (refused(op, a, disturbed || full_project(), before)) {
        move_count[MOVE_REFUSED] += !nothing;
        if (full_project() && !disturbed) {
            full_refusals[FULL_MORPH]++;
            if (a.status != DK_E_SET_FULL)
                fail("G: a move refused in a full project does not say so");
        }
        return;
    }
    if (nothing) {
        if (a.said != SUBJECT_NOTHING)
            fail("a move of MORPH with nothing to do did something");
        unchanged(before, 0, 0, "a move of MORPH with nothing to do changed a knob");
        return;
    }
    if (a.said != SUBJECT_DONE) {
        fail("nothing happened at a move of MORPH");
        return;
    }
    if (now.on[k] != MORPH)
        memset(moved.gone[k], 0, sizeof moved.gone[k]);
    now = moved;
    for (int m = 0; m < MOVE_REFUSED; m++)
        move_count[m] += move_met[m];
    move_count[MOVE_REFUSED] += w.failed_item != 0;
    /* a knob that took no write holds what it held, and MORPH holds that */
    if (w.failed_item && now.morphed[k][w.failed_track][w.failed_item] != NONE) {
        const int16_t holds = w.live.value[k][w.failed_track][w.failed_item];
        now.morphed[k][w.failed_track][w.failed_item] = holds;
        now.written[k][w.failed_track][w.failed_item] = holds;
        now.wrote[k][w.failed_track][w.failed_item] =
            holds != now.under[k][w.failed_track][w.failed_item];
    }
    check_knobs(now.on[k], "MORPH: a knob is not where the position puts it");
}

static void morph_off_op(enum op op, int disturbed, const world_project *before)
{
    const int on = !edit.slot && now.on[w.kit] == MORPH;
    const subject_answer a = subject_morph_off();
    if (refused(op, a, disturbed, before))
        return;
    full_offs[FULL_MORPH] += on && full_project();
    if ((a.said == SUBJECT_DONE) != on) {
        fail(on ? "MORPH was not put off" : "the off of MORPH did something with MORPH off");
        return;
    }
    if (on)
        is_off();
}

static void set_end(enum op op, int is_b, uint8_t slot, int disturbed, const world_project *before)
{
    const int on = now.on[w.kit] == MORPH;
    const subject_answer a = subject_set_end(is_b, slot);
    /* with MORPH on, the ends are saved already: a full project takes the change */
    if (refused(op, a, disturbed || (!on && full_project()), before))
        return;
    if (edit.slot) {
        if (a.said != SUBJECT_NOTHING)
            fail("SET A or B during EDIT did something");
        return;
    }
    if (a.said != SUBJECT_DONE) {
        fail("nothing happened at SET A or B");
        return;
    }
    if (is_b) {
        now.b = slot;
        now.a = now.a == slot ? 0 : now.a;
    } else {
        now.a = slot;
        now.b = now.b == slot ? 0 : now.b;
    }
    if (on)
        is_off();
    else
        unchanged(before, 0, 0, "SET A or B with MORPH off changed a knob");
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

/* The runtime loads the module anew when the settings of the project that comes differ, but not while the transport plays. */
static int loads_anew(const world_project *was)
{
    return memcmp(was->settings, w.live.settings, sizeof was->settings) != 0 && !w.recording &&
           rnd(2);
}

static void load_anew(void)
{
    subject_unload();
    subject_load();
    copied_full = 0;
}

static void load_project(void)
{
    static world_project was;
    was = w.live;
    w.recording = 0; /* a load stops the transport */
    for (int k = 0; k < WORLD_KITS; k++)
        replace_count[NEW_PROJECT][!memcmp(was.value[k], w.saved.value[k], sizeof was.value[k])] +=
            on_in(k) || w.replaced[k];
    memset(w.replaced, 0, sizeof w.replaced);
    /* what EDIT holds is of the project that goes, unless the one that comes holds the same way back */
    const world_setting *a = way_back_of(&was, edit.kit), *b = way_back_of(&w.saved, edit.kit);
    const int same = edit.slot && !memcmp(a, b, sizeof *a);
    const int16_t (*values)[WORLD_ITEMS] = w.saved.value[edit.kit];
    w.live = w.saved;
    /* a module that is loaded anew has seen nothing of the values that came: they are the user's own */
    const int anew = loads_anew(&was);
    if (same && !anew) {
        const int other = 1 - edit.kit;
        memcpy(w.live.value[edit.kit], was.value[edit.kit], sizeof was.value[edit.kit]);
        now.on[other] = at_save.on[other];
        now.broke[other] = at_save.broke[other];
        memcpy(now.own[other], at_save.own[other], sizeof now.own[other]);
        memcpy(now.written[other], at_save.written[other], sizeof now.written[other]);
        memcpy(now.wrote[other], at_save.wrote[other], sizeof now.wrote[other]);
        memcpy(now.under[other], at_save.under[other], sizeof now.under[other]);
        memcpy(now.excused[other], at_save.excused[other], sizeof now.excused[other]);
        memcpy(now.snap, at_save.snap, sizeof now.snap);
        w.kit = edit.kit; /* the loaded project is on EDIT's pattern */
        /* the same sounds: what the project's kit holds else counts as turns; a new sound ends EDIT */
        for (uint32_t t = 0; t < WORLD_TRACKS; t++)
            content(edit.kit, t, w.saved.name[edit.kit][t], values[t]);
    } else {
        edit.slot = 0;
        now = at_save;
    }
    if (anew)
        load_anew();
}

static void new_project(void)
{
    static world_project was;
    was = w.live;
    edit.slot = 0;
    static uint32_t made = 1;
    w.live.number = ++made;
    w.packed = 0; /* a new project is empty */
    memset(w.replaced, 0, sizeof w.replaced);
    memset(w.live.settings, 0, sizeof w.live.settings);
    memset(w.live.machine, 0, sizeof w.live.machine);
    for (int kit = 0; kit < WORLD_KITS; kit++)
        for (uint32_t t = 0; t < WORLD_TRACKS; t++)
            new_values(kit, t, other_name());
    memcpy(now.own, w.live.value, sizeof now.own);
    memset(now.wrote, 0, sizeof now.wrote);
    memset(now.excused, 0, sizeof now.excused);
    memset(now.snap, 0xff, sizeof now.snap);
    memset(now.on, 0, sizeof now.on);
    memset(now.gone, 0, sizeof now.gone);
    memset(now.broke, 0, sizeof now.broke);
    now.a = now.b = 0;
    now.position = 0;
    if (loads_anew(&was))
        load_anew();
}

/* A save and a load take the user a while: before them the timer has seen the new sounds of the live kit, EDIT of those of its own, and the module those of the
   other kit when the user goes there. */
static void timer_sees(void)
{
    const int k = w.kit, busy = w.busy_store, bad = w.bad_store, knobs = w.busy_knobs;
    w.busy_store = w.bad_store = w.busy_knobs = 0;
    for (int other = 0; other < WORLD_KITS; other++) {
        if (edit.slot && edit.kit == other)
            continue;
        w.kit = other;
        subject_see_replaced();
    }
    w.kit = k;
    if (edit.slot && (edit.kit == k || w.replaced[edit.kit])) {
        w.kit = edit.kit;
        look_for_new_sounds();
        passes(PASSES);
        if (edit.changed && !subject_editing()) {
            new_sound_ends++;
            end_edit(0, "E: after a new sound a knob of another track keeps the turn");
        }
        w.kit = k;
    }
    w.busy_store = busy;
    w.bad_store = bad;
    w.busy_knobs = knobs;
}

static void apply(enum op op)
{
    const int k = w.kit;
    const int fault = w.busy_store || w.busy_knobs || w.bad_store || w.fail_write || w.busy_place ||
                      w.fail_second;
    /* what may refuse any key; a full project refuses only what takes room */
    const int hard =
        w.busy_store || w.busy_knobs || w.bad_store || w.no_memory || w.busy_place || w.fail_second;
    const int key_fault = hard || full_project();
    trail[trail_n++] = names[op];
    ran_count[op]++;
    if (tracing)
        printf("  > %s\n", names[op]);
    static world_project before;
    before = w.live;
    /* the second write fails under a change of the page and under YES */
    if ((op < REMOVE1 || op > SNAP_CLEAR3) && op != YES)
        w.fail_second = w.fail_second && op == FAIL_SECOND;
    switch (op) {
    case PRESS1:
    case PRESS2:
    case PRESS3:
        press(op, (uint8_t)(op - PRESS1 + 1), hard, &before);
        break;
    case EDIT1:
    case EDIT3:
        begin_edit(op, op == EDIT1 ? 1 : 3, key_fault || w.recording, &before);
        break;
    case YES:
    case NO:
        /* with a new sound that no pass has seen, YES and NO wait */
        finish_edit(op, fault || (edit.slot && edit.changed) || (op == YES && full_project()),
                    &before);
        break;
    case PUT_BACK:
        put_back(op, fault, &before);
        break;
    case OPEN_PAGE:
        subject_open();
        break;
    case TURN_A:
    case TURN_B:
    case TURN_C:
        turn((uint32_t)w.selected, op == TURN_A   ? 0
                                   : op == TURN_B ? rnd(WORLD_ITEMS - 1)
                                                  : WORLD_COMMON + rnd(WORLD_OWN));
        break;
    case BURST:
        /* a MIDI sender moves up to 8 knobs at once, of any tracks */
        for (uint32_t n = 1 + rnd(8); n; n--)
            turn(rnd(WORLD_TRACKS), rnd(WORLD_ITEMS - 1));
        break;
    case TRACK:
        w.selected = (w.selected + 1) % WORLD_TRACKS;
        break;
    case SOUND_LOAD:
    case SOUND_SAME:
        replace_track((uint32_t)w.selected, op == SOUND_SAME);
        break;
    case SOUND_RELOAD: {
        /* the pattern or a track's sound is reloaded */
        const int was_on = on_in(k);
        for (uint32_t t = 0; t < WORLD_TRACKS; t++)
            new_values(k, t, w.live.name[k][t]);
        replace_count[RELOADED]
                     [!memcmp(before.value[k], w.live.value[k], sizeof before.value[k])] += was_on;
        break;
    }
    case KIT_LOAD:
    case CLEAR:
        replace_kit(k, 0, NEW_KIT);
        break;
    case KIT_AWAY:
    case KIT_AWAY_SAME:
        /* a pattern pasted or cleared in the background writes that kit */
        replace_kit(1 - k, op == KIT_AWAY_SAME, NEW_AWAY);
        break;
    case COPY:
        memcpy(clip, w.live.value[k], sizeof clip);
        memcpy(clip_name, w.live.name[k], sizeof clip_name);
        clip_full = 1;
        break;
    case PASTE:
        if (clip_full)
            replace(k, (1u << WORLD_TRACKS) - 1u, clip, clip_name, NEW_KIT);
        break;
    case REMOVE1:
    case REMOVE3:
        remove_knob(op, op == REMOVE1 ? 1 : 3, hard, &before);
        break;
    case SNAP_COPY1:
    case SNAP_COPY3:
        change_place(op, CHANGE_COPY, op == SNAP_COPY1 ? 1 : 3, key_fault, &before);
        break;
    case SNAP_PASTE1:
    case SNAP_PASTE3:
        change_place(op, CHANGE_PASTE, op == SNAP_PASTE1 ? 1 : 3, key_fault, &before);
        break;
    case SNAP_CLEAR1:
    case SNAP_CLEAR3:
        change_place(op, CHANGE_CLEAR, op == SNAP_CLEAR1 ? 1 : 3, hard, &before);
        break;
    case PATTERN:
        w.kit = 1 - w.kit;
        break;
    case QUEUED:
        w.queued = 1 - w.kit;
        break;
    case SAVE:
        timer_sees();
        w.saved = w.live;
        at_save = now;
        if (edit.slot)
            broken(&at_save);
        break;
    case LOAD:
        timer_sees();
        load_project();
        break;
    case NEW:
        new_project();
        break;
    case MODULE_OUT:
        w.unloaded = 1;
        break;
    case MODULE_IN:
        w.unloaded = 0;
        break;
    case MACHINE: {
        const uint32_t t = (uint32_t)w.selected;
        w.live.machine[k][t] ^= 1;
        /* the firmware gives the knobs of the new machine their defaults */
        for (uint32_t i = 0; i < WORLD_OWN; i++)
            mine(k, t, WORLD_COMMON + 1 + w.live.machine[k][t] * WORLD_OWN + i, (int16_t)i);
        break;
    }
    case BUSY_PLACE:
        w.busy_place = 1;
        break;
    case FAIL_SECOND:
        w.fail_second = 1;
        w.writes = 0;
        break;
    case BUSY_STORE:
        w.busy_store = 2;
        break;
    case BAD_STORE:
        w.bad_store = 2;
        break;
    case BUSY_KNOBS:
        w.busy_knobs = 2;
        break;
    case FAIL_WRITE:
        w.fail_write = 1;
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
        break_off();
        subject_load();
        copied_full = 0;
        break;
    case REC_ON:
        w.recording = 1;
        break;
    case REC_OFF:
        w.recording = 0;
        break;
    case GRID_ON:
        w.grid = 1;
        break;
    case GRID_OFF:
        w.grid = 0;
        break;
    case FILL:
        w.packed = 1;
        break;
    case EMPTY_OUT:
        w.packed = 0;
        break;
    case TRIG_TURN:
    case TRIG_CC:
        /* a turn by hand goes into the step in grid recording and the sound keeps its value; MIDI changes the sound */
        w.trig_held = 1;
        if (op == TRIG_CC || !w.grid)
            turn((uint32_t)w.selected, rnd(WORLD_ITEMS - 1));
        look_for_new_sounds();
        /* a busy call is one moment: the change is seen while the TRIG is held */
        w.busy_store = w.bad_store = w.busy_knobs = 0;
        passes(PASSES);
        w.trig_held = 0;
        break;
    case SET_A1:
    case SET_B2:
    case SET_B3:
        set_end(op, op != SET_A1, op == SET_A1 ? 1 : op == SET_B2 ? 2 : 3, hard, &before);
        break;
    case MORPH_A:
    case MORPH_B:
        morph_to(op, op == MORPH_A ? 0 : END, hard, &before);
        break;
    case MORPH_MID:
        /* a controller that trembles around the middle */
        morph_to(op, (int32_t)(61 + rnd(7)) * 256, hard, &before);
        break;
    case MORPH_ANY:
        morph_to(op, (int32_t)rnd(128) * 256, hard, &before);
        break;
    case MORPH_SWEEP:
        /* an LFO or a CC that moves it at every pass, also in small and fast steps */
        for (int n = 0; n < 12 && !broken_run; n++) {
            before = w.live;
            morph_to(op, (int32_t)rnd(128) * 256, fault || hard, &before);
            w.failed_item = 0;
        }
        break;
    case MORPH_OFF_OP:
        morph_off_op(op, hard, &before);
        break;
    default:
        break;
    }
}

/* What MORPH held is gone from a kit where it is off. */
static void forget_morph(void)
{
    for (int k = 0; k < WORLD_KITS; k++)
        if (now.on[k] != MORPH) {
            memset(now.morphed[k], 0xff, sizeof now.morphed[k]);
            memset(now.left[k], 0, sizeof now.left[k]);
        }
}

/* A fault lasts for the one operation after it; its passes run with it too. */
static void step(enum op op)
{
    const int fault_op = op >= BUSY_PLACE && op <= NO_MEMORY;
    if (script_n < SCRIPT)
        script[script_n++] = (int)op;
    apply(op);
    two_part_count += two_parts(w.kit);
    forget_morph();
    look_for_new_sounds();
    if (edit.slot)
        count_new_knobs();
    if (fault_op)
        return;
    /* a queued change comes while the next operation runs, and the next key may come before the timer has seen a new sound */
    if (op == QUEUED)
        return;
    if (replaces(op)) {
        w.busy_store = w.bad_store = w.busy_knobs = w.fail_write = w.busy_place = w.fail_second = 0;
        w.full = w.no_memory = 0;
        return;
    }
    /* a busy call is one moment; a full project and no memory also meet the passes after the operation */
    w.busy_store = w.bad_store = w.busy_knobs = w.fail_write = w.busy_place = w.fail_second = 0;
    passes(PASSES);
    w.full = w.no_memory = 0;
    if (broken_run)
        return;
    passes(PASSES);
    w.failed_item = 0;
    /* in another pattern EDIT may not have looked yet */
    if (edit.slot && edit.changed && (w.kit == edit.kit || !subject_editing())) {
        new_sound_ends++;
        if (subject_editing())
            fail("E: EDIT goes on with a new sound");
        else
            end_edit(0, "E: after a new sound a knob of another track keeps the turn");
    }
    if (subject_keys_taken() && !subject_editing())
        fail("F: a key stays taken with no EDIT");
    if (subject_editing() != edit.slot)
        fail(edit.slot ? "EDIT ended with no reason"
                       : "F: EDIT goes on after its project or module went");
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
    w.live.number = 1;
    for (int k = 0; k < WORLD_KITS; k++)
        for (uint32_t t = 0; t < WORLD_TRACKS; t++)
            for (uint32_t i = 1; i < WORLD_ITEMS; i++)
                w.live.value[k][t][i] = (int16_t)((i + t * 3 + (uint32_t)k * 7) % 20);
    memset(&now, 0, sizeof now);
    memcpy(now.own, w.live.value, sizeof now.own);
    memset(now.snap, 0xff, sizeof now.snap);
    memset(now.morphed, 0xff, sizeof now.morphed);
    memset(&edit, 0, sizeof edit);
    requested = 0;
    memset(asked_of_morph, 0xff, sizeof asked_of_morph);
    clip_full = 0;
    copied_full = 0;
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
    for (int i = 0; i < n; i++)
        now.snap[1][one[i][0]][one[i][1]] = 100;
    for (int i = 0; i < m; i++)
        now.snap[2][two[i][0]][two[i][1]] = 101;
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
    w.busy_store = w.bad_store = w.busy_knobs = w.full = w.no_memory = w.fail_write =
        w.fail_second = w.busy_place = 0;
    end_count[edit.slot         ? (w.kit == edit.kit ? END_EDITING : END_AWAY)
              : subject_broke() ? END_BROKE
              : subject_on()    ? END_ON
                                : END_NOTHING_ON]++;
    if (edit.slot) {
        w.kit = edit.kit;
        look_for_new_sounds();
        passes(PASSES);
        if (edit.changed) {
            end_edit(0, "E: after a new sound a knob of another track keeps the turn");
        } else if (subject_editing()) {
            static world_project before;
            before = w.live;
            finish_edit(NO, 0, &before);
        }
    }
    for (int k = 0; k < WORLD_KITS && !broken_run; k++) {
        w.kit = k;
        passes(PASSES);
        if (subject_broke()) {
            if (subject_put_back().said != SUBJECT_DONE)
                fail("refused, undisturbed: put back at the end");
        } else if (subject_on() == MORPH) {
            if (subject_morph_off().said != SUBJECT_DONE)
                fail("refused, undisturbed: off of MORPH at the end");
            full_offs[FULL_MORPH] += w.packed;
        } else if (subject_on()) {
            const uint8_t slot = subject_on();
            if (subject_press(slot).said != SUBJECT_OFF)
                fail("refused, undisturbed: off at the end");
            full_offs[FULL_SNAPSHOT] += w.packed;
        }
        subject_open();
        passes(PASSES);
        if (!broken_run)
            check_knobs(0, "D: with all off a knob does not hold the user's value");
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

/* The sequences that once found a fault, by the names of their operations. Each new find is added here. */
static const char *const found_once[][8] = {
    {"set 1", "busy place", "remove from 1"},
    {"set 1", "project save", "project load", "set 1"},
    {"set 1", "sound reload", "set 1"},
    {"edit 3", "burst", "yes"},
    {"set 1", "a write fails", "set 1"},
    {"set 1", "a write fails", "edit 3"},
    {"edit 1", "sound load"},
    {"set 2", "set 1"},
    {"set 1", "edit 1"},
    {"set 1", "turn", "set 1"},
    {"set 1", "a second write fails", "remove from 1"},
    {"set 1", "a second write fails", "clear snapshot 1"},
    {"set 1", "way back unreadable", "set 1"},
    {"set 1", "way back unreadable", "set 2"},
    {"turn any", "edit 1", "turn any", "project load"},
    {"set A 1", "set B 2", "morph near the middle", "turn", "morph to A"},
    {"set A 1", "set B 2", "morph near the middle", "a write fails", "morph to B"},
    {"set A 1", "set B 2", "morph near the middle", "a write fails", "morph all the time"},
    {"edit 3", "a second write fails", "yes"},
    {"set 1", "project filled", "set 1"},
    {"set 1", "project filled", "set 2"},
    {"project filled", "set 1"},
    {"set A 1", "set B 2", "morph to A", "project filled", "morph to B", "morph off"},
    {"set A 1", "set B 2", "project filled", "morph to B"},
    {"set 1", "sound load same", "set 1"},
    {"set 1", "kit same away", "pattern", "set 1"},
    {"set A 1", "set B 2", "morph to A", "sound load same", "morph to B", "morph off"},
    {"set 1", "track", "sound load same", "set 2", "set 2"},
    {"edit 1", "sound load same", "yes"},
    {"edit 1", "turn", "sound load same", "turn", "no"},
};

static enum op op_named(const char *name)
{
    for (int op = 0; op < OPS; op++)
        if (!strcmp(names[op], name))
            return (enum op)op;
    printf("no operation \"%s\"\n", name);
    exit(2);
}

static long sequences, steps;
#define STARTS 3 /* nothing on, a snapshot on, MORPH on */
static int only_start = -1;

/* Every sequence of `length` operations, from the start and with a snapshot on. */
static void all_of(int length)
{
    long codes = 1;
    for (int i = 0; i < length; i++)
        codes *= OPS;
    for (int start = 0; start < STARTS; start++) {
        if (only_start >= 0 && start != only_start)
            continue;
        for (long code = 0; code < codes; code++) {
            reset((uint32_t)code + 1u);
            if (start == 1)
                step(PRESS1);
            if (start == 2) {
                step(SET_A1);
                step(SET_B2);
                step(MORPH_MID);
            }
            long c = code;
            for (int i = 0; i < length && !broken_run; i++, c /= OPS, steps++)
                step((enum op)(c % OPS));
            finish();
            sequences++;
        }
    }
}

/* `model three START`: all sequences of three from one of the starts. `model [RANDOM]`: all sequences of two, the ones that once found a fault and RANDOM
   seeded long ones, 6000 for none. */
int main(int argc, char **argv)
{
    const int three = argc > 1 && !strcmp(argv[1], "three");
    const int random_runs = three ? 0 : argc > 1 ? atoi(argv[1]) : 6000;
    if (three) {
        only_start = argc > 2 ? atoi(argv[2]) : -1;
        all_of(3);
    } else {
        all_of(2);
        for (uint32_t n = 0; n < sizeof found_once / sizeof found_once[0]; n++, sequences++) {
            reset(n + 1u);
            for (int i = 0; i < 8 && found_once[n][i] && !broken_run; i++, steps++)
                step(op_named(found_once[n][i]));
            finish();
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
    for (int c = 0; c < CHANGES; c++)
        for (int k = 0; k < METS; k++) {
            printf("  %-6s met %-46s %ld\n", change_names[c], met_names[k], met_count[c][k]);
            /* only PASTE can succeed on an empty place */
            never += !met_count[c][k] && !(k == MET_EMPTY && c != CHANGE_PASTE);
        }
    printf("  REMOVE of the last knob %ld, a change that left the snapshot on %ld\n",
           last_knob_count, still_on_count);
    never += !last_knob_count + !still_on_count;
    for (int op = REMOVE1; op <= SNAP_CLEAR3; op++)
        never += !done_count[op];
    for (int op = SET_A1; op <= MORPH_OFF_OP; op++)
        never += !done_count[op];
    for (int m = 0; m < MOVES; m++) {
        printf("  MORPH met %-46s %ld\n", move_names[m], move_count[m]);
        never += !move_count[m];
    }
    for (int f = 0; f < FULLS; f++) {
        printf("  full project, %-10s off %ld, refused %ld\n", full_names[f], full_offs[f],
               full_refusals[f]);
        never += !full_offs[f] + !full_refusals[f];
    }
    for (int r = 0; r < REPLACES; r++) {
        printf("  with something on, %-34s other values %ld, equal %ld\n", replace_names[r],
               replace_count[r][0], replace_count[r][1]);
        never += !replace_count[r][0] + !replace_count[r][1];
    }
    printf("  YES saved and EDIT went on %ld\n", saved_in_edit);
    never += !saved_in_edit;
    printf("  EDIT ended by a new sound %ld, with more than 48 knobs %ld\n", new_sound_ends,
           overflowed);
    never += !new_sound_ends + !overflowed;
    printf("  steps with a way back in two parts %ld\n", two_part_count);
#ifdef SNAPSHOT_STORE_PART
    /* the run with small parts is there for these; what else occurred is the other run's */
    never = !two_part_count;
#endif
    int kinds = 0;
    for (int i = 0; i < FAILURES && failures[i].what; i++, kinds++)
        shortest(i);
    /* the sequences of three are looked at for failures alone */
    if (three)
        never = 0;
    if (never)
        printf("FAIL: %d operations or end states never occurred\n", never);
    return kinds || never;
}
