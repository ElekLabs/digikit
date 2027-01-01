/* digikit/shot, the peer voice: the machine contract in C for the ColdFire of a device without a SHARC DSP (the peer voice host,
   runtime/platform/peer-audio). The same playback as src/voice/dsp/shot.s, mono; the decoding is in src/voice/shot_voice.h.

   Position-independent code, integer arithmetic only: no FPU, no table, no library call and no 64-bit type. The floats of the block are built from
   their bits. Every function is `always_inline`, so no call and no absolute relocation is left.
   The pool rule (<dk/sample/pool.h>): `ready` and `token` of the record are read again in every block before the PCM is read, and the base is
   never kept from an earlier block. A record that is not ready or has another token than at note-on gives a silent block and DK_DONE. */
#include <dk/fixed/q31.h>
#include <dk/peer/loop_fade.h>
#include <dk/peer/loop_in_force.h>
#include <dk/peer/loop_piece.h>
#include <dk/peer/pcm16_reader.h>
#include "voice/shot_voice.h"
#include "voice/peer/ending.h"
#include "voice/peer/reading.h"
#include "voice/peer/turn.h"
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
INLINE void region_of(const int32_t *params, int32_t start_word, uint32_t frames, uint32_t *start,
                      uint32_t *end)
{
    *start = frame_of(start_word, frames);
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
    return shot_play_of((uint32_t)word >> 8);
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
    s->start_word = params[SHOT_P_START];
    region_of(params, s->start_word, frames, &start, &end);
    mode = play_of(params[SHOT_P_PLAY]);
    s->mode = mode;
    s->played.region.hi = (int32_t)end;
    s->index = (int32_t)(shot_play_reverses(mode) ? end - 1 : start);
    s->frac = 0;
    s->done = 0;
    return 0;
}

/* Keeps the reading of the last block, from where the cursor is, to fade out over the next blocks. Nothing when such a fade already runs. */
INLINE void leave(shot_state *s)
{
    if (s->tail_left)
        return;
    shot_reading_copy(&s->tail, &s->played);
    s->tail.cursor.index = s->index;
    s->tail.cursor.frac = s->frac;
    s->tail_left = SHOT_FADE_BLOCKS;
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
    uint32_t mode, frames, rate, base, done, forced = 0, reverse, loop, first, last, halved, gain,
                                             step;
    int32_t lo, hi, bottom, travel, index;
    dk_loop_piece piece;
    shot_reading now;
    const int16_t *pcm;
    shot_turned turned;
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

    turned = shot_turn(play_of(params[SHOT_P_PLAY]), s->mode, s->done, s->ending, s->tail_left);
    mode = turned.mode;
    if (turned.leaves) {
        leave(s);
        s->markers = (dk_loop_markers){0, 0, 0};
        s->in_force = (dk_loop_in_force){0, 0, 0};
    }
    s->mode = mode;
    reverse = shot_play_reverses(mode);
    loop = shot_play_loops(mode) && !s->ending;
    rate = rate_held(&s->held, in->pitch, params[SHOT_P_PITCH], rate);
    travel = dk_loop_travel(rate);
    index = s->index;
    /* While a short fade runs, a loop keeps the markers in force, so that no moved one takes the cursor out of its pass: they are read again when
       the fade has ended. (A turn leaves nothing in force.) */
    if (loop && s->tail_left && s->markers.end) {
        first = s->lead;
        piece = (dk_loop_piece){
            .first = s->markers.first, .end = s->markers.end, .fade = s->in_force.fade};
        last = piece.end;
    } else {
        region_of(params, loop ? params[SHOT_P_START] : s->start_word, frames, &first, &last);
        piece = loop_of(params, mode, frames, first, last);
    }
    if (loop) {
        s->lead = first;
        const dk_loop_markers_block block = dk_loop_markers_take(&s->markers, &piece, frames, index,
                                                                 rate, reverse, s->in_force.fade);
        piece = block.piece;
        if (block.jump) { /* the loop moved out of the pass: by the short fade to it */
            leave(s);
            index = (int32_t)(reverse ? piece.end - 1 : piece.first);
        }
        /* the range begins where the loop does; forwards with loop points, at START when that is before it */
        lo = (int32_t)(!reverse && shot_play_uses_loop_points(mode) && first < piece.first
                           ? first
                           : piece.first);
        hi = (int32_t)piece.end;
    } else {
        s->markers.end = 0;
        lo = reverse ? (int32_t)first : 0;
        hi = (int32_t)last;
    }
    bottom = loop ? (int32_t)piece.first : lo; /* where a loop goes back to */
    /* In a loop a cursor behind the piece (below it forward, above it in reverse) plays on into it, so that an edge that moves faster than the
       sound cannot restart it in every block. Not when the block can reach the far end: there the cursor goes into the region, as a wrap does. */
    if (loop) {
        if (!reverse) {
            /* one frame more: the interpolation reads the next frame too, and past `hi` it would wrap to the cursor's own start */
            if (index < lo && index + travel + 1 < hi)
                lo = index;
        } else if (index >= hi && index - travel >= bottom) {
            /* one frame above the cursor, the neighbour of the interpolation, inside the sample */
            hi = index + 2 < (int32_t)frames ? index + 2 : (int32_t)frames;
        }
    }
    /* A loop takes a cursor outside its range into the region. A one-shot that a marker ends reads on over the whole sample for the short fade: the cursor is
       outside the range, or END has come down and the block reaches it. */
    if (loop) {
        if (index < lo || index >= hi) {
            if (lo < hi) {
                leave(s);
                index = reverse ? hi - 1 : bottom;
            } else {
                forced = 1;
            }
        }
    } else if (!s->ending && shot_ends(reverse, index, lo, hi, s->played.region.hi, travel)) {
        s->ending = SHOT_FADE_BLOCKS;
    }
    if (s->ending || forced) {
        lo = 0;
        hi = (int32_t)frames;
        loop = 0;
    }
    now.cursor.index = index;
    now.cursor.frac = s->frac;
    now.region.lo = lo;
    now.region.hi = hi;
    now.region.loop = loop;
    now.region.first = loop ? bottom : lo;
    now.rate = rate;
    now.reverse = reverse;
    now.fade = loop ? dk_loop_in_force_take(&s->in_force, &piece, frames, index, rate, reverse) : 0;
    shot_reading_copy(&s->played, &now);
    done = shot_read(pcm, frames, &now, v[0], v[1], &halved) | forced;
    if (s->tail_left) { /* the two readings are mixed at half level */
        uint32_t tail_halved;
        if (!halved)
            for (uint32_t i = 0; i < DK_BLOCK; ++i)
                v[0][i] >>= 1;
        /* the output buffer holds the second read of this fade until the output is written */
        shot_read(pcm, frames, &s->tail, v[1], (int32_t *)out, &tail_halved);
        if (!tail_halved)
            for (uint32_t i = 0; i < DK_BLOCK; ++i)
                v[1][i] >>= 1;
        shot_crossfade(v[0], v[1], s->tail_left--);
        halved = 1;
    }
    /* A note that ends by itself falls from G to 0 in the block where it ends (step G / 31); one that a marker ended over the blocks of the short fade. */
    gain = gain_q32(SHOT_GAIN_BITS);
    step = done ? gain_q32(SHOT_RAMP_STEP_BITS) : 0;
    if (s->ending) {
        gain = gain / SHOT_FADE_BLOCKS * s->ending;
        step = done ? gain / 31 : gain_q32(SHOT_GAIN_BITS) / SHOT_FADE_SAMPLES;
        done |= !--s->ending;
    }
    s->index = now.cursor.index;
    s->frac = now.cursor.frac;
    s->done = done;
    if (!done)
        s->playhead = dk_playhead_pack(
            s->entry & (SHOT_POOL_ENTRIES - 1),
            (uint32_t)now.cursor
                .index); /* the entry this voice plays and the cursor, as the SHARC voice publishes them */
    dk_q31_gain_to_floats(out, v[0], gain, step);
    if (halved) /* one step of the exponent */
        for (uint32_t i = 0; i < DK_BLOCK; ++i)
            if (out[i] & 0x7fffffffu)
                out[i] += 1u << 23;
    return done ? DK_DONE : DK_OK;
stale:
    silence(out);
    s->done = 1;
    return DK_DONE;
}
