#include "wave_env.h"
#include "wave.h"

/* The page words of the 16 tracks, in knob units (AMT: 64 is 0; DEST: 0 .. 4). Kept in the module's settings under "env". */
static uint8_t g_word[16][WAVE_ENV_WORDS];
static const uint8_t g_default[WAVE_ENV_WORDS] = {0, 64, 0, 32, WAVE_BIPOLAR_ZERO, 0};
static const char *const g_dest[WAVE_ENV_DESTS] = {"OFF", "POSA", "POSB", "BLND", "WARP"};

/* The word of a track for the DSP: page word `index` of `track` in `_dk_page_word` (knob units << 8, sdk/dsp/contract/dk_page_word.inc),
   through core/dsp-link (the device-test build's form of the proposal docs/plans/machine-page-words.md). Without the link: no envelope. */
static void publish(unsigned track, unsigned index)
{
    if (wave.link)
        (void)dk_dsp_link_page_word_set(wave.link, track, index,
                                        (int32_t)((uint32_t)g_word[track][index] << 8));
}

void wave_env_load(void)
{
    uint8_t v[1 + sizeof g_word];
    int stored = wave.settings &&
                 dk_settings_get(wave.settings, "env", v, sizeof v) == (int32_t)sizeof v &&
                 v[0] == 1;
    for (unsigned t = 0; t < 16; t++)
        for (unsigned i = 0; i < WAVE_ENV_WORDS; i++) {
            uint8_t w = stored ? v[1 + t * WAVE_ENV_WORDS + i] : g_default[i];
            g_word[t][i] = i == WAVE_ENV_DEST ? (uint8_t)(w % WAVE_ENV_DESTS) : (uint8_t)(w & 127u);
            publish(t, i);
        }
}

static void keep(void)
{
    uint8_t v[1 + sizeof g_word];
    v[0] = 1;
    for (unsigned t = 0; t < 16; t++)
        for (unsigned i = 0; i < WAVE_ENV_WORDS; i++)
            v[1 + t * WAVE_ENV_WORDS + i] = g_word[t][i];
    if (wave.settings)
        (void)dk_settings_put(wave.settings, "env", v, sizeof v);
}

static uint8_t g_env_view; /* page 2 shows the envelope */

void wave_env_page_event(void *arg, const dk_page_event *event)
{
    if (event->version != 1 || event->size < sizeof(*event) || event->track >= 16 ||
        event->control > 6)
        return;
    if (event->control == 6) { /* H: the view */
        g_env_view = event->delta > 0;
        return;
    }
    if (!g_env_view) { /* the table view: A the seed, F the mode, G the frame count */
        dk_page_event tool = *event;
        if (event->control != 0 && event->control != 4 && event->control != 5)
            return;
        tool.control = event->control == 0 ? 0 : event->control - 3;
        wave_table_event(arg, &tool);
        return;
    }
    int32_t top = event->control == WAVE_ENV_DEST ? WAVE_ENV_DESTS - 1 : 127;
    int32_t delta =
        event->control == WAVE_ENV_DEST ? (event->delta < 0 ? -1 : event->delta > 0) : event->delta;
    int32_t v = (int32_t)g_word[event->track][event->control] + delta;
    g_word[event->track][event->control] = (uint8_t)(v < 0 ? 0 : v > top ? top : v);
    publish(event->track, event->control);
    keep();
}

/* A number 0 .. 127, or a signed one for AMT ("+12", "-5", "0"). */
static void number(char *out, int value, int sign)
{
    unsigned n = 0, m = (unsigned)(value < 0 ? -value : value);
    if (sign && value)
        out[n++] = value < 0 ? '-' : '+';
    if (m >= 100)
        out[n++] = (char)('0' + m / 100);
    if (m >= 10)
        out[n++] = (char)('0' + m / 10 % 10);
    out[n++] = (char)('0' + m % 10);
    out[n] = 0;
}

/* A line from (x0, y0) to (x1, y1), x0 <= x1, one column at a time. */
static void line(const dk_page_canvas_v1 *c, int x0, int y0, int x1, int y1)
{
    int last = y0;
    for (int x = x0; x <= x1; x++) {
        int y = x1 == x0 ? y1 : y0 + (y1 - y0) * (x - x0) / (x1 - x0);
        c->fill_rect(x, y < last ? y : last, x, y < last ? last : y, 1);
        last = y;
    }
}

#define ENV_TOP 22
#define ENV_BOTTOM 42
#define ENV_LEFT 6
#define ENV_SEG                                                                                    \
    22 /* the widest attack, decay and release; the sustain takes what is left of 96 columns */

void wave_env_page_draw(void *arg, const dk_page_frame *f)
{
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16)
        return;
    if (!g_env_view) {
        wave_table_draw(arg, f);
        return;
    }
    const dk_page_canvas_v1 *c = &f->canvas;
    const uint8_t *w = g_word[f->track];
    static const char *const name[4] = {"ATK", "DEC", "SUS", "REL"};
    static const int box[4] = {6, 34, 60,
                               84}; /* the left edges of the stock top row's boxes over A .. D */
    char text[6];
    /* The top row: ATK, DEC and SUS over A, B and C (D is TBL). */
    for (int i = 0; i < 3; i++) {
        number(text, w[i], 0);
        c->text(box[i] + 4, 8, text);
        c->text(box[i] + 2, 18, name[i]);
    }
    c->text(box[3] + 2, 8, "TBL");
    /* The shape: up to 1 in ATK, down to SUS in DEC, held, down to 0 in REL. */
    int height = ENV_BOTTOM - ENV_TOP;
    int a = ENV_LEFT + w[WAVE_ENV_ATK] * ENV_SEG / 127, d = a + 1 + w[WAVE_ENV_DEC] * ENV_SEG / 127;
    int r = ENV_LEFT + 96 - w[WAVE_ENV_REL] * ENV_SEG / 127 - 1,
        sus = ENV_BOTTOM - w[WAVE_ENV_SUS] * height / 127;
    line(c, ENV_LEFT, ENV_BOTTOM, a, ENV_TOP);
    line(c, a, ENV_TOP, d, sus);
    line(c, d, sus, r, sus);
    line(c, r, sus, ENV_LEFT + 96, ENV_BOTTOM);
    /* The bottom row over E F G H: REL, AMT, DEST, and the way back to the tables. */
    number(text, w[WAVE_ENV_REL], 0);
    c->text(8, 52, "REL");
    c->text(24, 52, text);
    number(text, (int)w[WAVE_ENV_AMT] - WAVE_BIPOLAR_ZERO, 1);
    c->text(40, 52, w[WAVE_ENV_AMT] == WAVE_BIPOLAR_ZERO ? "AMT" : text);
    c->text(60, 52, g_dest[w[WAVE_ENV_DEST] % WAVE_ENV_DESTS]);
    c->text(88, 52, "TBL");
}
