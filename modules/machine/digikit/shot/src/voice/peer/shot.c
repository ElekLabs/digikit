/* digikit/shot, the peer voice: the machine contract in C for the ColdFire of a device without a SHARC DSP (the peer voice host,
   runtime/platform/peer-audio). The same playback as src/voice/dsp/shot.s, mono; the decoding is in src/voice/shot_voice.h.

   Position-independent code, integer arithmetic only: no FPU, no table, no library call and no 64-bit type. The floats of the block are built from
   their bits. Every function is `always_inline`, so no call and no absolute relocation is left.
   The pool rule (<dk/sample/pool.h>): `ready` and `token` of the record are read again in every block before the PCM is read, and the base is
   never kept from an earlier block. A record that is not ready or has another token than at note-on gives a silent block and DK_DONE. */
#include <dk/fixed/q31.h>
#include <dk/peer/loop_fade.h>
#include <dk/peer/loop_piece.h>
#include <dk/peer/pcm16_reader.h>
#include "voice/shot_voice.h"
#include "shot_piece.h"

#define INLINE static inline __attribute__((always_inline)) SHOT_TEXT

SHOT_DATA const dk_machine_desc shot_desc = {
    .magic = DK_MAGIC,
    .contract = DK_MACHINE_V1,
    .n_params = SHOT_P_COUNT,
    .voices =
        8, /* the digital tracks of the peer; 8 states of sizeof(shot_state) fit its voice slot */
    .state_bytes = sizeof(shot_state),
    .state_clear_bytes = offsetof(shot_state, pool),
    .max_call_depth = 0,
    .stack_bytes =
        204, /* the frame of render and its return address: the packer refuses a voice that uses more */
};

/* The playhead word sits in the cleared part of the state, so a new note never starts from the old word (<dk/host/playhead.h>). */
SHOT_DATA const dk_voice_playhead shot_playhead = {
    .state_offset = offsetof(shot_state, playhead),
};

SHOT_DATA const dk_voice_pool shot_pool = {
    .state_offset = offsetof(shot_state, pool),
    .entries = SHOT_POOL_ENTRIES,
};

/* The parameter defaults of src/shot_params.h: a newly chosen SHOT starts from them on a device that keeps the previous machine's knob words (payload.h, DKPV 3). */
SHOT_DATA const dk_voice_defaults shot_defaults = {
    .value = {[SHOT_P_SMP] = SHOT_D_SMP,
              [SHOT_P_START] = SHOT_D_START,
              [SHOT_P_END] = SHOT_D_END,
              [SHOT_P_PLAY] = SHOT_D_PLAY,
              [SHOT_P_PITCH] = SHOT_D_PITCH,
              [SHOT_P_LOOP] = SHOT_D_LOOP,
              [SHOT_P_XFD] = SHOT_D_XFD,
              DK_VOICE_NO_DEFAULT},
};

/* a * b >> s for 0 < s < 32, when the result fits 32 bits. */
INLINE uint32_t mulsh(uint32_t a, uint32_t b, uint32_t s)
{
    return (dk_q31_mulhi_u32(a, b) << (32 - s)) | ((a * b) >> s);
}

/* frames * word / SHOT_WORD_SPAN rounded, at most frames. */
INLINE uint32_t frame_of(int32_t word, uint32_t frames)
{
    uint32_t w = word < 0 ? 0 : (uint32_t)word > SHOT_WORD_SPAN ? SHOT_WORD_SPAN : (uint32_t)word;
    uint32_t whole = frames / 32512u, rest = (frames % 32512u) * w;
    uint32_t f = whole * w + rest / 32512u;
    if (2 * (rest % 32512u) >= 32512u)
        ++f;
    return f > frames ? frames : f;
}

/* The frames a note plays, [start, end) (src/shot_piece.h). */
INLINE void region_of(const int32_t *params, uint32_t frames, uint32_t *start, uint32_t *end)
{
    *start = frame_of(params[SHOT_P_START], frames);
    *end = frame_of(params[SHOT_P_END], frames);
    shot_piece(start, end, frames);
}

/* The cursor rate magnitude, Q16.16: srcrate / 48000 * 2^x with x in octaves = (semitones * 2048) / 24576. */
INLINE uint32_t rate_of(int32_t pitch, int32_t pitch_word, uint32_t rate_hz)
{
    int32_t s = (pitch - 60 * 256) * 8 + (pitch_word - SHOT_PITCH_NEUTRAL) * 3;
    int32_t n = s >= 0 ? s / 24576 : -((-s + 24575) / 24576);
    uint32_t r = (uint32_t)(s - n * 24576), base, p, x, k;
    if (n > 8)
        n = 8, r = 0;
    if (n < -8)
        n = -8, r = 0;
    /* 2^(r / 24576) = exp(x), x = ln2 * r / 24576 in Q28, as a Taylor series of Horner steps (error below 1e-9) */
    x = mulsh(186065280u, ((r << 15) + 1) / 3, 28);
    p = 1u << 28;
    for (k = 10; k > 0; --k)
        p = (1u << 28) + mulsh(x, p, 28) / k;
    base = ((rate_hz > (1u << 20) ? (1u << 20) : rate_hz) * 512 + 187) /
           375; /* srcrate * 65536 / 48000 */
    r = mulsh(base, (p + 2048) >> 12, 16);
    if (n >= 0) {
        r = r > (SHOT_RATE_MAX >> n) ? SHOT_RATE_MAX : r << n;
    } else {
        r = (r + (1u << (-n - 1))) >> -n;
    }
    return r < 1 ? 1 : r > SHOT_RATE_MAX ? SHOT_RATE_MAX : r;
}

/* The rate of this block: computed only when the pitch, the PITCH word or the sample's rate changed. */
INLINE uint32_t rate_held(shot_rate *held, int32_t pitch, int32_t knob, uint32_t hz)
{
    if (!held->rate || held->pitch != pitch || held->knob != knob || held->hz != hz) {
        held->pitch = pitch;
        held->knob = knob;
        held->hz = hz;
        held->rate = rate_of(pitch, knob, hz);
    }
    return held->rate;
}

/* float32 bits to the 32-bit fixed point gain G * 2^32 (G below 1): mantissa 1.m * 2^e. */
INLINE uint32_t gain_q32(uint32_t bits)
{
    uint32_t mant = (bits & 0x7fffff) | 0x800000;
    uint32_t down = 127 - ((bits >> 23) & 0xff); /* the value is mant * 2^-(down + 23) */
    return mant << (32 - 23 - down);
}

/* The pool entry that plays for an SMP word: the word's unit (0 .. 127, so a modulated word anywhere in 0 .. 0x7f00 selects) clamped to the last slot,
   then the nearest published entry at or below it, else the nearest above; SHOT_POOL_ENTRIES when none is published. */
INLINE uint32_t shot_select(const shot_state *s, int32_t word)
{
    uint32_t sel = word <= 0 ? 0 : (uint32_t)word >> 8, i;
    if (sel >= SHOT_POOL_ENTRIES)
        sel = SHOT_POOL_ENTRIES - 1;
    for (i = sel + 1; i-- > 0;)
        if (s->pool[i].ready)
            return i;
    for (i = sel + 1; i < SHOT_POOL_ENTRIES; ++i)
        if (s->pool[i].ready)
            return i;
    return SHOT_POOL_ENTRIES;
}

/* The mode of the PLAY word. */
INLINE uint32_t play_of(int32_t word)
{
    uint32_t mode = (uint32_t)word >> 8;
    return mode > SHOT_PLAY_FWD_LOOP_PLUS ? SHOT_PLAY_FWD_LOOP_PLUS : mode;
}

/* The loop and the fade of this block, from the rule of <dk/sample/loop_piece.h>: a mode that ignores LOOP and XFD gives the loop START to END with no fade. */
INLINE dk_loop_piece loop_of(const int32_t *params, uint32_t mode, uint32_t frames, uint32_t start,
                             uint32_t end)
{
    const shot_loop_words words = shot_loop_words_of(mode, params[SHOT_P_LOOP], params[SHOT_P_XFD]);
    const dk_loop_input in = {.start = start,
                              .end = end,
                              .loop = frame_of(words.loop, frames),
                              .frames = frames,
                              .least = shot_least(frames),
                              .amount = words.fade < 0 ? 0 : (uint32_t)words.fade,
                              .reverse = shot_play_reverses(mode)};
    return dk_loop_piece_inline(&in);
}

/* A block of 32 from the cursor at `index`, `travel` frames long, can sound a fade of `fade` frames of the loop `first` to `end`. */
INLINE int reaches_fade(int32_t index, int32_t travel, int32_t first, int32_t end, uint32_t fade,
                        uint32_t reverse)
{
    if (!fade)
        return 0;
    if (reverse)
        return index - travel - 1 < first + (int32_t)fade;
    return index + travel + 1 >= end - (int32_t)fade;
}

/* The fade in force. A new loop holds at once. A new length holds from the next pass: it is taken in a block that sounds neither the old nor the new fade, so no
   weight jumps under a sounding frame. A loop that a block covers whole takes it at once. */
INLINE uint32_t fade_held(shot_state *s, const dk_loop_piece *piece, int32_t index, int32_t travel,
                          uint32_t reverse)
{
    const uint32_t longer = piece->fade > s->fade ? piece->fade : s->fade;
    if (s->fade_first != piece->first || s->fade_end != piece->end ||
        travel + 8 >= (int32_t)(piece->end - piece->first) ||
        !reaches_fade(index, travel, (int32_t)piece->first, (int32_t)piece->end, longer, reverse)) {
        s->fade_first = piece->first;
        s->fade_end = piece->end;
        s->fade = piece->fade;
    }
    return s->fade;
}

SHOT_TEXT int32_t shot_note_on(void *state, const dk_voice_in *in, const int32_t *params)
{
    shot_state *s = state;
    uint32_t index = shot_select(s, params[SHOT_P_SMP]);
    const volatile dk_sample_pool_entry *e;
    uint32_t frames, start, end, mode;
    (void)in;
    s->token = 0;
    s->done = 1;
    if (index >= SHOT_POOL_ENTRIES)
        return 0; /* no published entry: render ends the voice */
    e = &s->pool[index];
    if (!e->ready || e->fmt != DK_SAMPLE_POOL_FMT_PCM16 || !e->frames)
        return 0;
    frames = e->frames;
    s->token = e->token;
    s->entry = index;
    region_of(params, frames, &start, &end);
    mode = play_of(params[SHOT_P_PLAY]);
    s->index = (int32_t)(shot_play_reverses(mode) ? end - 1 : start);
    s->frac = 0;
    s->done = 0;
    return 0;
}

INLINE void silence(uint32_t *out)
{
    for (uint32_t i = 0; i < DK_BLOCK; ++i)
        out[i] = 0;
}

SHOT_TEXT int32_t shot_render(void *state, const dk_voice_in *in, const int32_t *params)
{
    shot_state *s = state;
    uint32_t *out = (uint32_t *)in->out;
    const volatile dk_sample_pool_entry *e = &s->pool[s->entry & (SHOT_POOL_ENTRIES - 1)];
    int32_t (*v)[DK_BLOCK] = s->block;
    uint32_t mode, frames, rate, base, done = 0, forced = 0, reverse, loop, first, last, fade,
                                       reads = 1;
    int32_t lo, hi, start, end, bottom, travel;
    dk_pcm16_cursor c, at[2];
    dk_pcm16_region region[2];
    dk_loop_piece piece;
    const int16_t *pcm;
    s->playhead = 0; /* set again below while the voice sounds */
    if (s->done || !s->token) {
        silence(out);
        return DK_DONE;
    }
    /* the pool rule: ready and token before anything is read, the fields next, and the same check again before the PCM */
    if (!e->ready || e->token != s->token)
        goto stale;
    frames = e->frames;
    rate = e->rate;
    base = e->base_l;
    if (!e->ready || e->token != s->token || !frames)
        goto stale;
    pcm = SHOT_PCM(base);

    mode = play_of(params[SHOT_P_PLAY]);
    reverse = shot_play_reverses(mode);
    loop = mode != SHOT_PLAY_REV && mode != SHOT_PLAY_FWD;
    region_of(params, frames, &first, &last);
    start = (int32_t)first;
    end = (int32_t)last;
    rate = rate_held(&s->held, in->pitch, params[SHOT_P_PITCH], rate);
    piece = loop_of(params, mode, frames, first, last);
    lo = reverse || loop ? start : 0;
    hi = end;
    bottom = loop ? (int32_t)piece.first : lo; /* where a loop goes back to */
    c.index = s->index;
    c.frac = s->frac;
    travel = (int32_t)(rate >> 11) + 1; /* the frames a block of 32 can move, rounded up */
    /* In a loop a cursor behind the piece (below it forward, above it in reverse) plays on into it, so that an edge that moves faster than the
       sound cannot restart it in every block. Not when the block can reach the far end: there the cursor goes into the region, as a wrap does. */
    if (loop) {
        if (!reverse) {
            /* one frame more: the interpolation reads the next frame too, and past `hi` it would wrap to the cursor's own start */
            if (c.index < lo && c.index + travel + 1 < hi)
                lo = c.index;
        } else if (c.index >= hi && c.index - travel >= bottom) {
            /* one frame above the cursor, the neighbour of the interpolation, inside the sample */
            hi = c.index + 2 < (int32_t)frames ? c.index + 2 : (int32_t)frames;
        }
    }
    /* a cursor outside the range: a loop goes into the region, anything else renders this block over the whole sample and ends the voice */
    if (c.index < lo || c.index >= hi) {
        if (loop && lo < hi) {
            c.index = reverse ? hi - 1 : bottom;
        } else {
            lo = 0;
            hi = (int32_t)frames;
            forced = 1;
        }
    }
    region[0].lo = lo;
    region[0].hi = hi;
    region[0].loop = loop && !forced;
    region[0].first = region[0].loop ? bottom : lo;
    at[0] = c;
    fade = region[0].loop ? fade_held(s, &piece, c.index, travel, reverse) : 0;
    if (reaches_fade(c.index, travel, bottom, hi, fade, reverse)) {
        const dk_loop_fade_read second = dk_loop_fade_second(&c, &region[0], fade, reverse);
        at[1] = second.cursor;
        region[1] = second.region;
        reads = 2;
    }
    for (uint32_t k = 0; k < reads; ++k)
        done |= dk_pcm16_read(pcm, &at[k], &region[k], rate, reverse, v[k]) & (k == 0);
    if (reads == 2)
        dk_loop_fade_mix(v[0], v[1], c, &region[0], rate, reverse, fade);
    c = at[0];
    done |= forced;
    s->index = c.index;
    s->frac = c.frac;
    s->done = done;
    if (!done)
        s->playhead = dk_playhead_pack(
            s->entry & (SHOT_POOL_ENTRIES - 1),
            (uint32_t)c
                .index); /* the entry this voice plays and the cursor, as the SHARC voice publishes them */
    dk_q31_gain_to_floats(out, v[0], gain_q32(SHOT_GAIN_BITS),
                          done ? gain_q32(SHOT_RAMP_STEP_BITS) : 0);
    if (reads == 2) /* the mix is at half level: one step of the exponent */
        for (uint32_t i = 0; i < DK_BLOCK; ++i)
            if (out[i] & 0x7fffffffu)
                out[i] += 1u << 23;
    return done ? DK_DONE : DK_OK;
stale:
    silence(out);
    s->done = 1;
    return DK_DONE;
}
