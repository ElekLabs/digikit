/* core/voice-pool: the shared voice pool (DT2 1.17, docs/plans/voice-pool.md). Runs in the block interrupt (vector 191), called by the hooks in
   hooks.s: vp_note_on and vp_note_off for every note event of the block, vp_frame once the frame for the next block is built.

   The DSP plays frame slot k on its voice pair 2k, 2k+1, whatever the slot holds; the ColdFire puts track t in slot t. The pool lets a track with
   VOICES n > 1 hold up to n slots: each note-on takes a free slot (a slot whose gate is released: the home slot first, else the one released longest
   ago), or, when none is free, the slot of the oldest note (Digitone style). A track at its count reuses its own oldest note. The frame then gets, in
   every slot, the words and the sound block of the track that owns it, with the note's own pitch and velocity, and the track masks (trig, release,
   filter trig, filter release, the type-1 event) move with the slots. A slot that changes track while it may still sound is first faded: its volume
   word goes to 0 for VP_FADE blocks, then the new note starts. With every track at VOICES 1 the slots never move and the frame is the stock one. */
#include <stdint.h>

#include "pool.h"

#pragma GCC optimize("no-jump-tables")

/* Anchors (module.toml [object.externs]). */
extern volatile uint8_t vp_frame_buf[];   /* cf.voice.value.frame: the frame of the next block */
extern volatile int32_t vp_pitch[16];     /* cf.voice.value.pitch: the last note-on's note << 16 */
extern volatile uint16_t vp_velocity[16]; /* cf.voice.value.velocity */
extern volatile int32_t
    vp_amp_left[32]; /* cf.voice.value.amp_left: [t] the amp length, [16 + t] the filter length */
extern volatile int32_t vp_block_ticks;                       /* cf.voice.value.block_ticks */
extern uint32_t vp_stock_not_midi(void *obj, uint32_t track); /* cf.voice.fn.track_not_midi */

/* Frame layout (finding: docs/plans/voice-pool.md section 2). Byte offsets into the frame. */
#define F_TRIG 0x22
#define F_REL 0x24
#define F_FTRIG 0x26
#define F_FREL 0x28
#define F_EVT1 0x73a
#define F_SOUND 0xda /* + 0x60 t: the sound block */
#define SOUND_LEN 0x60
#define GAP_LO                                                                                     \
    0x14 /* sound block bytes 0x14..0x1f: the slice bounds, written only by a type-6 trig */
#define GAP_LEN 12
#define SOUND_VOL 0x50 /* AMP VOL (mirror 59) in the sound block */
#define SOUND_REL 0x46 /* AMP REL (mirror 54) */
#define TYPE_SLICE 6
#define NWORDS 11
static const uint16_t WORD_OFF[NWORDS] = {0x02,  0x34,  0x54,  0x74,  0x94, 0xb4,
                                          0x73c, 0x75c, 0x77c, 0x79c, 0x7bc};
#define W_PITCH 0
#define W_VEL 1
#define W_TYPE 4

#define FLAG_SAMPLE 0x80
#define FLAG_FILTER 0x200

#define NQ 48 /* note events per block */

typedef struct {
    uint8_t owner; /* the track whose notes the slot plays (counts toward its VOICES) */
    uint8_t src;  /* the track whose sound is in the slot this block (the old owner while fading) */
    uint8_t gate; /* amp gate held */
    uint8_t fgate; /* filter gate held */
    uint8_t cur;   /* in the owner's latest note-on (follows its slide); else the pitch is frozen */
    uint8_t pend;  /* blocks left of the fade before the pending note starts; 0 none */
    uint8_t used;  /* the slot has played a note */
    uint8_t prel;  /* a release came for the pending note */
    int8_t note;   /* the raw note byte of the note (note-off match) */
    uint8_t pn;    /* the transposed note, 0..127 */
    uint16_t pword; /* the pitch word (frozen when not cur) */
    uint16_t vel;   /* the velocity word */
    int32_t acd;    /* ticks left of the amp length; 0 none */
    int32_t fcd;    /* ticks left of the filter length */
    uint32_t t_on;  /* block of the note-on */
    uint32_t t_off; /* block of the release */
    uint32_t
        win; /* blocks the release may still sound after t_off (from the track's AMP REL); 0xffffffff for ever */
    /* the pending note (while pend) */
    int8_t n_note;
    uint8_t n_pn;
    uint16_t n_vel;
    uint16_t n_flags;
    int32_t n_acd;
} voice;

typedef struct {
    uint8_t kind; /* 1 on, 2 off */
    uint8_t track;
    int8_t note;
    uint8_t nchord;
    int8_t chord[3]; /* semitones from the note */
    uint16_t flags;
    uint16_t vel;
    int32_t pitch;
    int32_t acd;
} event;

uint8_t vp_voices[16]; /* VOICES per track; 0 and 1: one voice */
static voice g_v[16];
static event g_q[NQ];
static uint32_t g_nq;
static uint32_t g_now;
static uint8_t g_init;
static uint16_t g_mod;             /* slots written with another track's sound in the last block */
static uint8_t g_gap[16][GAP_LEN]; /* the stock slice bounds of each slot */
static uint8_t g_lnote[16];        /* the transposed note of each track's last note-on */
/* Shadow of the stock frame: the words and the sound block of each track. */
static uint16_t g_sw[16][NWORDS];
static uint8_t g_ss[16][SOUND_LEN];

/* Diagnostics, read by the device test: the last 32 note starts {block, track, slot, note, how}, the counts and the per-slot state. */
vp_log_entry vp_log[VP_LOG];
uint32_t vp_log_n;
uint32_t vp_stats[4]; /* note starts, steals (a gated note cut), fades, dropped events */
uint8_t vp_owner[16];
uint8_t vp_gate[16];

static inline uint16_t rd16(uint32_t off)
{
    return *(volatile uint16_t *)(vp_frame_buf + off);
}
static inline void wr16(uint32_t off, uint16_t v)
{
    *(volatile uint16_t *)(vp_frame_buf + off) = v;
}
static inline uint32_t lim(uint32_t t)
{
    return vp_voices[t] > 1 ? vp_voices[t] : 1u;
}

static void init(void)
{
    for (uint32_t k = 0; k < 16; k++) {
        g_v[k].owner = (uint8_t)k;
        g_v[k].src = (uint8_t)k;
        g_v[k].cur = 1;
    }
    g_init = 1;
}

void vp_note_on(uint32_t track, const uint8_t *entry, const uint8_t *ev)
{
    uint32_t flags = *(const uint32_t *)(ev + 0x38);
    if (track > 15 || !(flags & FLAG_SAMPLE))
        return;
    if (g_nq >= NQ) {
        vp_stats[3]++;
        return;
    }
    event *e = &g_q[g_nq++];
    e->kind = 1;
    e->track = (uint8_t)track;
    e->note = (int8_t)entry[2];
    e->flags = (uint16_t)flags;
    e->pitch = vp_pitch[track];
    e->vel = vp_velocity[track];
    e->acd = vp_amp_left[track];
    e->nchord = 0;
    /* NOT2..NOT4 of a sequencer trig: the next entries of the trig's list, 0x40 + semitones from NOT1 (0xff none). Only for a pool track: a
       stock track plays NOT1 alone. */
    int32_t idx = *(const int32_t *)(ev + 0x20);
    if (lim(track) > 1 && idx >= 0) {
        const uint8_t *pool = *(const uint8_t *const *)(ev + 0x1c);
        for (uint32_t n = 0; n < 3; n++) {
            idx = *(const int16_t *)(pool + 0xd000 + 2 * idx);
            if (idx < 0)
                break;
            uint8_t b = pool[6 * idx + 2];
            if (b != 0xff && e->nchord < 3)
                e->chord[e->nchord++] = (int8_t)(b - 0x40);
        }
    }
}

void vp_note_off(uint32_t track, const uint8_t *entry, const uint8_t *ev)
{
    (void)ev;
    if (track > 15)
        return;
    if (g_nq >= NQ) {
        vp_stats[3]++;
        return;
    }
    event *e = &g_q[g_nq++];
    e->kind = 2;
    e->track = (uint8_t)track;
    e->note = (int8_t)entry[2];
}

/* Does the track want a chord for a note recorded while others are held (0) or the stock answer? */
uint32_t vp_track_not_midi(void *obj, uint32_t track)
{
    if (track < 16 && lim(track) > 1)
        return 0;
    return vp_stock_not_midi(obj, track);
}

static void log_start(uint32_t track, uint32_t k, uint32_t pn, uint32_t how)
{
    vp_log_entry *l = &vp_log[vp_log_n % VP_LOG];
    l->block = g_now;
    l->track = (uint8_t)track;
    l->slot = (uint8_t)k;
    l->note = (uint8_t)pn;
    l->how = (uint8_t)how;
    vp_log_n++;
    vp_stats[0]++;
}

static inline int active(const voice *v)
{
    return v->gate || v->pend;
}

/* The blocks a release of AMP REL `r` (0..127) may still sound: measured at REL 32 (the default), the tail of a stock sample voice is 60 dB down after
   about 5.5 s (8250 blocks); the release time is taken to double every 16 steps of REL (an estimate, docs/plans/voice-pool.md). REL 127: for ever. */
static uint32_t release_blocks(uint32_t r)
{
    static const uint16_t pow16[16] = {4096, 4277, 4467, 4664, 4871, 5087, 5312, 5547,
                                       5793, 6049, 6317, 6597, 6889, 7194, 7512, 7845};
    if (r >= 127)
        return 0xffffffffu;
    int32_t e = (int32_t)r - 32;
    uint32_t b = (8250u * pow16[e & 15]) >> 12;
    int32_t sh = e >> 4; /* floor */
    return sh >= 0 ? b << sh : b >> -sh;
}

/* A slot whose last note was released and may still sound (Nina style: these go after the free slots and before the held notes). */
static inline int releasing(const voice *v)
{
    return !active(v) && v->used && g_now - v->t_off < v->win;
}
static inline int is_free(const voice *v)
{
    return !active(v) && !releasing(v);
}

/* The oldest note (by note-on) among the slots in `mask` that pass `ok`, or 16. */
static uint32_t oldest(uint32_t mask, int (*ok)(const voice *))
{
    uint32_t best = 16;
    for (uint32_t k = 0; k < 16; k++) {
        const voice *v = &g_v[k];
        if (!(mask >> k & 1) || !ok(v))
            continue;
        if (best == 16 || (int32_t)(v->t_on - g_v[best].t_on) < 0)
            best = k;
    }
    return best;
}

/* The slot for a new note of `track`; `taken` holds the slots already started in this block. Order: at its VOICES count its own releasing note,
   else its own oldest held note; else the home slot when free, else the free slot released longest ago; else the oldest releasing note of any
   track, else the oldest held note. A VOICES 1 track keeps its one slot while it releases (the stock retrigger). */
static uint32_t pick(uint32_t track, uint32_t taken)
{
    uint32_t own = 0, n = 0, k, best = 16;
    for (k = 0; k < 16; k++)
        if (g_v[k].owner == track && !(taken >> k & 1)) {
            own |= 1u << k;
            if (active(&g_v[k]) || (lim(track) == 1 && releasing(&g_v[k])))
                n++;
        }
    if (n >= lim(track)) {
        if ((k = oldest(own, releasing)) != 16)
            return k;
        if ((k = oldest(own, active)) != 16)
            return k;
    }
    uint32_t avail = ~taken & 0xffffu;
    if ((avail >> track & 1) && is_free(&g_v[track]))
        return track;
    for (k = 0; k < 16; k++) {
        const voice *v = &g_v[k];
        if (!(avail >> k & 1) || !is_free(v))
            continue;
        if (best == 16 || (int32_t)(v->t_off - g_v[best].t_off) < 0)
            best = k;
    }
    if (best != 16)
        return best;
    if ((k = oldest(avail, releasing)) != 16)
        return k;
    if ((k = oldest(avail, active)) != 16)
        return k;
    return track;
}

static void start(voice *v, uint32_t track, int8_t note, uint32_t pn, uint16_t vel, int32_t acd,
                  uint32_t flags, int32_t fcd)
{
    v->owner = (uint8_t)track;
    v->src = (uint8_t)track;
    v->gate = 1;
    v->fgate = (flags & FLAG_FILTER) ? 1 : 0;
    v->fcd = v->fgate ? fcd : 0;
    v->used = 1;
    v->note = note;
    v->pn = (uint8_t)pn;
    v->vel = vel;
    v->acd = acd;
    v->t_on = g_now;
}

/* Bits of `mask` (one per track) moved to the slots of each track's latest note-on. */
static uint16_t remap(uint16_t mask)
{
    uint16_t out = 0;
    if (!mask)
        return 0;
    for (uint32_t k = 0; k < 16; k++)
        if (g_v[k].cur && !g_v[k].pend && (mask >> g_v[k].owner & 1))
            out |= (uint16_t)(1u << k);
    return out;
}

void vp_frame(void)
{
    if (!g_init)
        init();
    g_now++;
    const int32_t q = vp_block_ticks;
    const uint16_t T = rd16(F_TRIG), R = rd16(F_REL), F = rd16(F_FTRIG), FR = rd16(F_FREL),
                   M = rd16(F_EVT1);
    uint16_t trig = 0, rel = 0, ftrig = 0, frel = 0, taken = 0, noted = 0;

    /* Lengths of the notes that are not the latest of their track (the stock counters release the latest), and the fades. */
    for (uint32_t k = 0; k < 16; k++) {
        voice *v = &g_v[k];
        if (v->pend) {
            if (--v->pend == 0) { /* the fade is over: the pending note starts */
                start(v, v->owner, v->n_note, v->n_pn, v->n_vel, v->n_acd, v->n_flags,
                      vp_amp_left[16 + v->owner]);
                trig |= (uint16_t)(1u << k);
                if (v->fgate)
                    ftrig |= (uint16_t)(1u << k);
                if (v->prel) {
                    rel |= (uint16_t)(1u << k);
                    v->prel = 0;
                }
                log_start(v->owner, k, v->pn, 2);
            }
            continue;
        }
        if (v->acd > 0 && (v->acd -= q) < 1 && !v->cur)
            rel |= (uint16_t)(1u << k);
        if (v->fcd > 0 && (v->fcd -= q) < 1 && !v->cur)
            frel |= (uint16_t)(1u << k);
    }

    /* The block's note events, in order. */
    for (uint32_t i = 0; i < g_nq; i++) {
        const event *e = &g_q[i];
        uint32_t t = e->track;
        if (e->kind == 2) { /* note-off: the oldest held note of the track with that note */
            uint32_t best = 16;
            for (uint32_t k = 0; k < 16; k++) {
                const voice *v = &g_v[k];
                if (v->owner != t || !active(v) || (v->pend ? v->n_note : v->note) != e->note)
                    continue;
                if (best == 16 || (int32_t)(v->t_on - g_v[best].t_on) < 0)
                    best = k;
            }
            if (best != 16) {
                if (g_v[best].pend)
                    g_v[best].prel = 1;
                else {
                    rel |= (uint16_t)(1u << best);
                    if (g_v[best].fgate)
                        frel |= (uint16_t)(1u << best);
                }
            }
            continue;
        }
        if (!(T >> t & 1)) /* the stock frame has no trig for it (a muted track) */
            continue;
        if (!(noted >> t &
              1)) { /* the track's first note-on of the block: its older notes freeze their pitch */
            noted |= (uint16_t)(1u << t);
            for (uint32_t k = 0; k < 16; k++)
                if (g_v[k].owner == t)
                    g_v[k].cur = 0;
        }
        int32_t base = e->pitch >> 16;
        for (uint32_t c = 0; c <= e->nchord; c++) {
            int32_t pn = base + (c ? e->chord[c - 1] : 0);
            pn = pn < 0 ? 0 : pn > 127 ? 127 : pn;
            uint32_t k = pick(t, taken);
            voice *v = &g_v[k];
            taken |= (uint16_t)(1u << k);
            uint32_t how = 0;
            if (v->gate)
                vp_stats[1]++, how = 1;
            if (v->owner != t &&
                v->used) { /* another track's slot that may still sound: fade it first */
                if (v->gate)
                    rel |= (uint16_t)(1u << k);
                if (v->fgate)
                    frel |= (uint16_t)(1u << k);
                v->gate = 0;
                v->fgate = 0;
                v->src = v->owner;
                v->owner = (uint8_t)t;
                v->pend = VP_FADE;
                v->prel = 0;
                v->cur = 1;
                v->n_note = c ? (int8_t)(e->note + e->chord[c - 1]) : e->note;
                v->n_pn = (uint8_t)pn;
                v->n_vel = e->vel;
                v->n_flags = e->flags;
                v->n_acd = e->acd;
                v->t_on = g_now;
                vp_stats[2]++;
                continue;
            }
            start(v, t, c ? (int8_t)(e->note + e->chord[c - 1]) : e->note, (uint32_t)pn, e->vel,
                  e->acd, e->flags, vp_amp_left[16 + t]);
            v->cur = 1;
            trig |= (uint16_t)(1u << k);
            if (v->fgate)
                ftrig |= (uint16_t)(1u << k);
            log_start(t, k, (uint32_t)pn, how);
        }
    }
    g_nq = 0;
    for (uint32_t t = 0; t < 16; t++)
        if (noted >> t & 1)
            g_lnote[t] = (uint8_t)(vp_pitch[t] >> 16);

    /* The stock masks, moved with the slots. A filter trig without a note-on goes to the track's latest notes. A release of every track (a stop
       that kills the sound) releases every slot. */
    uint16_t rm = R == 0xffff ? 0xffff : remap(R);
    for (uint32_t k = 0; k < 16; k++)
        if (g_v[k].pend && g_v[k].cur && (R >> g_v[k].owner & 1))
            g_v[k].prel = 1;
    rel |= rm;
    ftrig |= remap((uint16_t)(F & ~noted));
    frel |= remap(FR);
    uint16_t evt1 = remap(M);
    for (uint32_t k = 0; k < 16; k++) {
        voice *v = &g_v[k];
        if (rel >> k & 1) {
            if (v->gate) {
                v->t_off = g_now;
                v->win = release_blocks(rd16(F_SOUND + SOUND_LEN * v->owner + SOUND_REL) >> 8);
            }
            v->gate = 0;
            v->acd = 0;
        }
        if (frel >> k & 1) {
            v->fgate = 0;
            v->fcd = 0;
        }
    }

    /* Is the frame the stock one? Every slot holds its own track's latest note and no fade runs. */
    uint32_t stock = 1;
    for (uint32_t k = 0; k < 16 && stock; k++) {
        const voice *v = &g_v[k];
        if (v->owner != k || v->pend || (!v->cur && active(v)))
            stock = 0;
    }
    if (stock) { /* the stock frame is right as it is; the latest notes take their pitch from it (it freezes when a newer note comes) */
        for (uint32_t k = 0; k < 16; k++) {
            if (g_v[k].cur)
                g_v[k].pword = rd16(WORD_OFF[W_PITCH] + 2 * k);
            vp_owner[k] = g_v[k].owner;
            vp_gate[k] = g_v[k].gate;
        }
        g_mod = 0;
        return;
    }

    /* The slots that get another track's sound (dest) and the tracks whose sound they get (srcs). */
    uint16_t dest = 0, srcs = 0;
    for (uint32_t k = 0; k < 16; k++) {
        uint32_t src = g_v[k].pend ? g_v[k].src : g_v[k].owner;
        if (src != k) {
            dest |= (uint16_t)(1u << k);
            srcs |= (uint16_t)(1u << src);
        }
    }
    /* The slice bounds are not rebuilt every block: put back the stock bounds of a slot written in the last block, unless its own trig wrote new
       ones, and keep the stock bounds of a slot written now; then shadow the stock pitch words and the words and sound blocks to be copied. */
    for (uint32_t t = 0; t < 16; t++) {
        volatile uint8_t *gap = vp_frame_buf + F_SOUND + SOUND_LEN * t + GAP_LO;
        if ((g_mod >> t & 1) && !((T >> t & 1) && rd16(WORD_OFF[W_TYPE] + 2 * t) == TYPE_SLICE))
            for (uint32_t i = 0; i < GAP_LEN; i++)
                gap[i] = g_gap[t][i];
        else if ((g_mod | dest) >> t & 1)
            for (uint32_t i = 0; i < GAP_LEN; i++)
                g_gap[t][i] = gap[i];
        g_sw[t][W_PITCH] = rd16(WORD_OFF[W_PITCH] + 2 * t);
        if (!(srcs >> t & 1))
            continue;
        for (uint32_t w = 0; w < NWORDS; w++)
            g_sw[t][w] = rd16(WORD_OFF[w] + 2 * t);
        const volatile uint8_t *s = vp_frame_buf + F_SOUND + SOUND_LEN * t;
        for (uint32_t i = 0; i < SOUND_LEN; i++)
            g_ss[t][i] = s[i];
    }

    uint16_t mod = 0;
    for (uint32_t k = 0; k < 16; k++) {
        voice *v = &g_v[k];
        uint32_t src = v->pend ? v->src : v->owner;
        if (src != k) {
            for (uint32_t w = 0; w < NWORDS; w++)
                wr16(WORD_OFF[w] + 2 * k, g_sw[src][w]);
            volatile uint8_t *d = vp_frame_buf + F_SOUND + SOUND_LEN * k;
            for (uint32_t i = 0; i < SOUND_LEN; i++)
                d[i] = g_ss[src][i];
            mod |= (uint16_t)(1u << k);
        }
        if (!v->pend &&
            v->cur) { /* the latest notes follow the track's pitch (slide) at their interval */
            int32_t p =
                (int32_t)g_sw[src][W_PITCH] + (((int32_t)v->pn - (int32_t)g_lnote[src]) << 8);
            v->pword = (uint16_t)(p < 0 ? 0 : p > 0x7fff ? 0x7fff : p);
        }
        if (v->used || src != k) {
            wr16(WORD_OFF[W_PITCH] + 2 * k, v->pword);
            wr16(WORD_OFF[W_VEL] + 2 * k, v->vel);
        }
        if (v->pend) {
            wr16(F_SOUND + SOUND_LEN * k + SOUND_VOL, 0);
            mod |= (uint16_t)(1u << k);
        }
        vp_owner[k] = v->owner;
        vp_gate[k] = v->gate;
    }
    g_mod = mod;
    wr16(F_TRIG, trig);
    wr16(F_REL, rel);
    wr16(F_FTRIG, ftrig);
    wr16(F_FREL, frel);
    wr16(F_EVT1, evt1);
}
