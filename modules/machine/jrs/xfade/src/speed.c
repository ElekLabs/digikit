/* speed.c: XFADE's SPEED knob (speed.h). The DSP plays a bar length from its own words and the tempo page word (src/dsp/speed.inc); this file
   picks the bar length a FUNC turn snaps to: the next one, in the turn's direction, whose speed lies past the current one, as the stock FUNC + TUNE
   snaps to the next octave. The region a page last drew of the selected track (its sample's frames, STRT and LEN; a held trig's p-locks while it is
   held) and the tempo give each bar length's speed; one that needs more than 4x or less than 0.25x is skipped. A plain turn (xfade_speed_plain) stays in
   the free range and stops at its ends; from a bar length it goes back to the free value that plays the speed the bar length plays now. */
#include "xfade.h"
#include <dk/platform/dsp_link.h>
#include <dk/platform/ui.h>

#define BARS 6        /* codes 0 .. 5: 8, 4, 2, 1, 1/2, 1/4 bars (log2 of the bars: 3 - code) */
#define LOG_MAX 16384 /* speeds as 8192 * log2(speed): the stretch's range 0.25x .. 4x */
#define TEMPO_MS 20
#define FREE_TOP                                                                                   \
    (((XFADE_SPEED_SYNC - 1) << 8) | 0x7f) /* the top of a plain turn: the last word shown +57 */

static struct {
    uint32_t frames;
    int32_t start, len; /* words, unit << 8 */
} seen[16];
static dk_dsp_link *tempo_link;
static dk_ui *tempo_ui;

static void tempo_tick(void *arg)
{
    (void)arg;
    uint32_t t = dk_machine_tempo();
    if (!tempo_link || !t)
        return;
    /* every track: the word belongs to the track, and a set of an unchanged value sends nothing (shortcut: another machine's word 7 on a
       track without XFADE is overwritten; a machine type test per track if one ever uses it) */
    for (uint32_t track = 0; track < 16; track++)
        dk_dsp_link_page_word_set(tempo_link, track, XFADE_PW_TEMPO, (int32_t)t);
}

void xfade_speed_open(dk_module_ctx *ctx, dk_param *speed)
{
    dk_param_fine(speed);
    dk_param_step(speed, xfade_speed_step, 0);
    dk_param_plain(speed, xfade_speed_plain, 0);
    if (dk_dsp_link_open(ctx, &tempo_link) != DK_OK)
        tempo_link = 0;
    if (dk_ui_open(ctx, &tempo_ui) != DK_OK || dk_ui_tick(tempo_ui, tempo_tick, 0, TEMPO_MS) != 0)
        tempo_ui = 0;
}

void xfade_speed_close(void)
{
    if (tempo_ui)
        dk_ui_tick(tempo_ui, tempo_tick, 0, 0);
    tempo_ui = 0;
    tempo_link = 0;
}

void xfade_speed_seen(const dk_page_frame *f, uint32_t frames)
{
    seen[f->track].frames = frames;
    seen[f->track].start = f->word_values[XFADE_P_START];
    seen[f->track].len = f->word_values[XFADE_P_LEN];
}

/* 2^(k / 32) in Q31 (bit 31 set): the steps of log2_8192. */
static const uint32_t exp2_32[32] = {
    0x80000000, 0x82cd8699, 0x85aac368, 0x88980e81, 0x8b95c1e4, 0x8ea4398b, 0x91c3d374, 0x94f4efa9,
    0x9837f052, 0x9b8d39ba, 0x9ef53261, 0xa2704303, 0xa5fed6aa, 0xa9a15ab5, 0xad583eea, 0xb123f582,
    0xb504f334, 0xb8fbaf47, 0xbd08a39f, 0xc12c4cca, 0xc5672a11, 0xc9b9bd86, 0xce248c15, 0xd2a81d92,
    0xd744fccb, 0xdbfbb798, 0xe0ccdeec, 0xe5b906e7, 0xeac0c6e8, 0xefe4b99c, 0xf5257d15, 0xfa83b2db};

/* 8192 * log2(v), v > 0: the table's 1/32 steps, linear in between (within 0.0001 of an octave). */
static int32_t log2_8192(uint32_t v)
{
    int32_t e = 31;
    while (!(v & 0x80000000u)) {
        v <<= 1;
        e--;
    }
    int k = 31;
    while (exp2_32[k] > v)
        k--;
    uint32_t lo = exp2_32[k], span = (k < 31 ? exp2_32[k + 1] : 0u) - lo; /* 2^32 - lo at the top */
    return e * 8192 + k * 256 + (int32_t)((v - lo) / ((span >> 8) + 1u));
}

/* The free SPEED word that plays bar length `code` of the track's region now, as src/dsp/speed.inc computes the factor: region * T / (48000 x 7200 x
   2^(5 - code)), the region from the fine START and LEN words, the stock pool's rate (48 kHz), T outside 3600 .. 36000 taken as 14400. The word is
   0x4000 + 8192 * log2(factor). 0 and nothing set without a region. */
static int synced_word(uint32_t track, int code, int32_t *out)
{
    uint32_t t = dk_machine_tempo();
    if (t < 3600u || t > 36000u)
        t = 14400u;
    if (track >= 16 || !seen[track].frames)
        return 0;
    int32_t s = seen[track].start, e = s + seen[track].len;
    if (e > 0x7f00)
        e = 0x7f00;
    if (e <= s)
        return 0;
    uint32_t region = (uint32_t)((uint64_t)seen[track].frames * (uint32_t)(e - s) / 0x7f00u);
    if (!region)
        return 0;
    *out =
        0x4000 + log2_8192(region) + log2_8192(t) - log2_8192(48000u * 28800u) - 8192 * (3 - code);
    return 1;
}

int32_t xfade_speed_plain(void *arg, int32_t raw, int32_t delta)
{
    (void)arg;
    if (raw >= XFADE_SPEED_SYNC << 8) {
        /* a bar length: the free value of the speed it plays (else the top, the free value next to the bar lengths), then the turn */
        int code = (raw >> 8) - XFADE_SPEED_SYNC;
        int32_t track = dk_selected_track(), w;
        if (code > BARS - 1)
            code = BARS - 1;
        raw = track >= 0 && synced_word((uint32_t)track, code, &w) ? w : FREE_TOP;
    }
    raw += delta;
    return raw < 0 ? 0 : raw > FREE_TOP ? FREE_TOP : raw;
}

static int32_t bar_word(int code)
{
    return (XFADE_SPEED_SYNC + code) << 8;
}

int32_t xfade_speed_step(void *arg, int32_t raw, int32_t delta)
{
    (void)arg;
    int dir = delta > 0 ? 1 : delta < 0 ? -1 : 0;
    int sync = raw >= XFADE_SPEED_SYNC << 8;
    int code = sync ? (raw >> 8) - XFADE_SPEED_SYNC : -1;
    int32_t one;
    if (!dir)
        return raw;
    if (code > BARS - 1)
        code = BARS - 1;
    int32_t track = dk_selected_track();
    if (track < 0 || !synced_word((uint32_t)track, 3, &one)) {
        /* no region known: the bar lengths in order, entered at one bar */
        if (!sync)
            return bar_word(3);
        code += dir;
        return bar_word(code < 0 ? 0 : code > BARS - 1 ? BARS - 1 : code);
    }
    one -= 0x4000; /* 8192 * log2 of one bar's speed */
    int32_t cur = sync ? one - 8192 * (3 - code) : raw - 0x4000;
    for (int i = 0; i < BARS; i++) {
        int c = dir > 0 ? i : BARS - 1 - i;
        int32_t at = one - 8192 * (3 - c);
        if (at < -LOG_MAX || at > LOG_MAX)
            continue;
        if (dir > 0 ? at > cur : at < cur)
            return bar_word(c);
    }
    return raw;
}

const char *xfade_speed_text(int32_t raw, char out[6])
{
    static const char *const bars[BARS] = {"8BAR", "4BAR", "2BAR", "1BAR", "1/2B", "1/4B"};
    if (raw >= XFADE_SPEED_SYNC << 8) {
        int code = (raw >> 8) - XFADE_SPEED_SYNC;
        return bars[code > BARS - 1 ? BARS - 1 : code];
    }
    int v = ((raw + 0x80) >> 8) - XFADE_SPEED_ZERO;
    unsigned m = (unsigned)(v < 0 ? -v : v), n = 0;
    if (v)
        out[n++] = v < 0 ? '-' : '+';
    if (m >= 10)
        out[n++] = (char)('0' + m / 10);
    out[n++] = (char)('0' + m % 10);
    out[n] = 0;
    return out;
}
