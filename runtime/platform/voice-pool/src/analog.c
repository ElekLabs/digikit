/* core/voice-pool: ANALOG, voice component modelling (docs/plans/voice-pool.md section 8; the method of voicecomponentmodeling.com).
   Each track has x virtual voices (4, 5, 6 or 8; default 6), each with a fixed, curated set of component offsets: most near nominal, one or two
   further off, as in VCM's Memorymoog model. A note takes the next virtual voice (round robin, wrapping at x) or the lowest one its track does not
   hold (BACKTRACK, Jupiter-8 style). RANDOM ignores x: each note draws fresh offsets, every one uniform within the span the profiles below cover.
   ANALOG (0..127 per track) scales every offset linearly, the profiles below at 36 and 3.5 times them at 127 (a clearly detuned old
   polysynth); 0 is the stock frame. Offsets at 127: pitch (at most about 35 cents) and a pitch error that grows across the keyboard, filter
   cutoff, filter envelope amount and its attack, decay and release, the amp envelope, the level and the drive (each at most about 14 knob
   steps); plus a slow drift of the pitch, about 3 cents in all at 127 (under 1 at 36, VCM's measured VCO jitter). The pitch goes to
   the DSP as a fine offset (src/dsp/para.s scales the voice's step), the rest are added to the slot's sound block words. */
#include <stdint.h>

#include "pool.h"

#pragma GCC optimize("no-jump-tables", "no-tree-loop-distribute-patterns")

uint8_t vp_analog[16]; /* ANALOG per track, 0..127 */
uint8_t vp_vcm[16];    /* virtual voices (4, 5, 6, 8; 0 = 6) | VP_VCM_BACKTRACK or VP_VCM_RANDOM */
static uint8_t g_rr[16];
/* RANDOM: a note's "virtual voice" is one of 32 per track that holds its draw (the seed of its offsets); the PRNG is a xorshift. */
static uint32_t g_seed[16][32];
static uint32_t g_rng; /* zero at the boot, as the module's other state */

/* The profiles of the eight virtual voices at ANALOG 36 (scaled(), 3.5 times at 127), in 1/256 knob steps (the words are knob << 8), the pitch in 1/100 cent. Voice 0 is
   nominal; 5 and 7 are the outliers. */
typedef struct {
    int16_t cents;    /* pitch */
    int16_t keytrack; /* pitch error at 60 semitones from C4, growing linearly */
    int16_t cutoff;   /* FLTR FREQ */
    int16_t env;      /* FLTR ENV depth */
    int16_t fenv;     /* FLTR ATK, DEC, REL */
    int16_t aenv;     /* AMP ATK, DEC, REL */
    int16_t level;    /* AMP VOL */
    int16_t drive;    /* FX OVERDRIVE */
} profile;

static const profile PROFILES[8] = {
    {0, 0, 0, 0, 0, 0, 0, 0},
    {160, 90, 307, -205, 230, -154, -102, 154},
    {-230, -70, -230, 282, -205, 179, 77, 358},
    {80, 40, 102, 77, 102, 77, -51, 77},
    {-110, -140, -410, -128, 333, -256, 128, 256},
    {590, 280, 742, 563, -486, 410, -256, 589},
    {-340, 50, -154, -384, 179, -102, 51, 26},
    {-1000, -360, -1075, 717, 666, -563, -461, 1024},
};

/* Which profiles x virtual voices use: the outliers stay in every set. */
static const uint8_t SETS[4][8] = {
    {0, 1, 2, 5},             /* 4 */
    {0, 1, 2, 3, 5},          /* 5 */
    {0, 1, 2, 3, 4, 5},       /* 6 */
    {0, 1, 2, 3, 4, 5, 6, 7}, /* 8 */
};

uint32_t vp_vcm_count(uint32_t t)
{
    uint32_t n = vp_vcm[t] & 0x0f;
    return n == 4 || n == 5 || n == 8 ? n : 6;
}

static uint32_t xorshift(uint32_t x)
{
    x ^= x << 13;
    x ^= x >> 17;
    return x ^ x << 5;
}

/* RANDOM's spans: each parameter's lowest and highest offset in PROFILES. */
static const int16_t LO[8] = {-1000, -360, -1075, -384, -486, -563, -461, 0};
static const int16_t HI[8] = {590, 280, 742, 717, 666, 410, 128, 1024};

/* An offset `x` of the profiles at ANALOG `a`: x at 36 (127 x 2/7), 3.5 x at 127. */
static int32_t scaled(int32_t x, int32_t a)
{
    return x * a * 7 / 254;
}

static const profile *prof(uint32_t t, uint32_t vv, profile *tmp)
{
    if (vp_vcm[t] & VP_VCM_RANDOM) {
        uint32_t x = g_seed[t][vv & 31u];
        if (!x) /* a note from before RANDOM was picked: no draw yet */
            x = (vv + 1u) * 0x9e3779b9u;
        int16_t *o = &tmp->cents;
        for (uint32_t i = 0; i < 8; i++) {
            x = xorshift(x);
            o[i] = (int16_t)(LO[i] + (int32_t)(((x >> 16) * (uint32_t)(HI[i] - LO[i] + 1)) >> 16));
        }
        return tmp;
    }
    uint32_t n = vp_vcm_count(t);
    uint32_t set = n == 4 ? 0 : n == 5 ? 1 : n == 8 ? 3 : 2;
    return &PROFILES[SETS[set][vv % n]];
}

/* The virtual voice of a new note of `t`; `held` has bit i set for each virtual voice the track's sounding notes hold. */
uint32_t vp_analog_assign(uint32_t t, uint32_t held)
{
    if (vp_vcm[t] &
        VP_VCM_RANDOM) { /* the next of the 32 that no held note holds, with a fresh draw */
        uint32_t vv = g_rr[t] & 31u;
        for (uint32_t i = 0; i < 31 && (held >> vv & 1); i++)
            vv = (vv + 1) & 31u;
        g_rr[t] = (uint8_t)((vv + 1) & 31u);
        g_rng = xorshift(g_rng ^ 0x2545f491u);
        g_seed[t][vv] = g_rng;
        return vv;
    }
    uint32_t n = vp_vcm_count(t);
    if (vp_vcm[t] & VP_VCM_BACKTRACK) {
        for (uint32_t i = 0; i < n; i++)
            if (!(held >> i & 1))
                return i;
    }
    uint32_t vv = g_rr[t] % n;
    g_rr[t] = (uint8_t)((vv + 1) % n);
    return vv;
}

/* A slow sine of the phase (32-bit), as a Q14 value: a parabola, |error| < 6 %. */
static int32_t slow_sin(uint32_t ph)
{
    int32_t x = (int32_t)(ph >> 17) - 16384; /* -16384 .. 16383 across the period */
    int32_t a = x < 0 ? -x : x;
    int32_t y = (x * (16384 - a)) >> 12; /* 4 x (1 - |x|): -16384 .. 16384 */
    return -y;
}

/* The pitch offset of a note in 1/100 cent: the voice's offset, its key-tracking error at transposed note `pn` and the drift at block `now`. */
int32_t vp_analog_cents(uint32_t t, uint32_t vv, uint32_t pn, uint32_t now)
{
    uint32_t a = vp_analog[t];
    if (!a)
        return 0;
    profile tmp;
    const profile *p = prof(t, vv, &tmp);
    int32_t c = p->cents + (p->keytrack * ((int32_t)pn - 60)) / 60;
    /* drift: two slow sines per virtual voice (about 0.07 and 0.2 Hz at 1500 blocks a second), 25 + 20 hundredths of a cent before scaled():
       under 1 cent from the lowest to the highest at 36, about 3 at 127 */
    uint32_t k = t * 8u + vv;
    uint32_t r1 = 200000u + 37000u * (k % 7u), r2 = 520000u + 61000u * (k % 5u);
    int32_t d =
        (25 * slow_sin(now * r1 + k * 0x9e3779b9u) + 20 * slow_sin(now * r2 + k * 0x7f4a7c15u)) >>
        14;
    return scaled(c + d, (int32_t)a);
}

static void add(volatile uint8_t *snd, uint32_t off, int32_t d)
{
    volatile uint16_t *w = (volatile uint16_t *)(snd + off);
    int32_t v0 = *w, v = v0 + d;
    /* never onto the top step from below: 127 is "infinite" on the envelope times (a REL of 126 must still release) */
    int32_t top = v0 >= 0x7f00 ? 0x7f00 : 0x7eff;
    *w = (uint16_t)(v < 0 ? 0 : v > top ? top : v);
}

/* Adds the voice's component offsets to a slot's sound block (the block offsets of docs/plans/voice-pool.md section 2). */
void vp_analog_sound(uint32_t t, uint32_t vv, volatile uint8_t *snd)
{
    int32_t a = vp_analog[t];
    if (!a)
        return;
    profile tmp;
    const profile *p = prof(t, vv, &tmp);
    add(snd, 0x22, scaled(p->cutoff, a)); /* FREQ */
    add(snd, 0x26, scaled(p->env, a));    /* ENV depth */
    add(snd, 0x2a, scaled(p->fenv, a));   /* FLTR ATK */
    add(snd, 0x2c, scaled(p->fenv, a));   /* FLTR DEC */
    add(snd, 0x30, scaled(p->fenv, a));   /* FLTR REL */
    add(snd, 0x3e, scaled(p->aenv, a));   /* AMP ATK */
    add(snd, 0x42, scaled(p->aenv, a));   /* AMP DEC */
    add(snd, 0x46, scaled(p->aenv, a));   /* AMP REL */
    add(snd, 0x50, scaled(p->level, a));  /* VOL */
    add(snd, 0x5c, scaled(p->drive, a));  /* OVERDRIVE */
}
