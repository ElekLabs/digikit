/* The stock pulse driver leaves the underlying color intact and restores the current
 * base on expiry. Never set a permanent layer or send panel packets from the tool. */
#include "leds.h"
#include "dk_fw_input.h"
#include "dkrt.h"

extern const uintptr_t led_base_lit __asm__("cf.input.site.led_base_lit");
extern const uintptr_t led_color_lit __asm__("cf.input.site.led_pulse_color_lit");
extern const uintptr_t led_ticks_lit __asm__("cf.input.site.led_pulse_ticks_lit");

/* Logical ids are one-based. The three native arrays use zero-based panel indices. */
enum { SAMPLING = 8, RECORD = 10, TRIG = 26, TRACKS = 16 };
enum { RED = 0x11, GREEN = 0x21, DIM_WHITE = 0x7a, COLOR = 0xf0 };
/* The panel timer runs at 120 Hz. A lost callback leaves about 133 ms of light.
 * Normal close, cancellation and mode changes release it on the same UI pass. */
enum { PULSE_TICKS = 16, REFRESH_TICKS = 6 };

struct pulse {
    uint8_t color, ticks;
};

static struct pulse capture_light, trigs[TRACKS];
static uint32_t last_capture, armed_at, shown;

static uint8_t base(uint32_t id)
{
    return ((const volatile uint8_t *)led_base_lit)[id - 1];
}

static uint32_t left(uint32_t id)
{
    return ((const volatile uint32_t *)led_ticks_lit)[id - 1];
}

static void show(struct pulse *p, uint32_t id, uint8_t color)
{
    if (!color && !p->color)
        return;
    uint32_t ticks = left(id);
    if (ticks && (!p->color || ticks > p->ticks ||
                  ((const volatile uint8_t *)led_color_lit)[id - 1] != p->color)) {
        /* A native pulse has taken priority. Leave it alone, including on close. */
        p->color = 0;
        return;
    }
    /* Leave any colored base alone, including the live playhead and held trigs. */
    if (base(id) & COLOR)
        color = 0;
    if (!color) {
        if (ticks)
            dk_fw_input_led_pulse(id, 0, 0);
        p->color = 0;
        return;
    }
    if (p->color != color || ticks <= REFRESH_TICKS) {
        dk_fw_input_led_pulse(id, PULSE_TICKS, color);
        p->color = color;
        ticks = PULSE_TICKS;
    }
    p->ticks = (uint8_t)ticks;
}

void tool_leds_update(uint32_t capture, uint32_t linked, uint32_t eligible)
{
    uint32_t on = capture == 2;
    if (capture == 1) {
        uint32_t now = dkrt_blocks();
        if (last_capture != 1)
            armed_at = now;
        /* Start lit on every new arm. 512 audio blocks is about a third of a second. */
        on = !((now - armed_at) & 512u);
    }
    last_capture = capture;
    show(&capture_light, SAMPLING, on ? RED : 0);

    uint32_t wanted = (linked | eligible) & 0xffffu;
    if (wanted && ((base(RECORD) & COLOR) || left(RECORD)))
        wanted = 0;
    if (!(shown | wanted))
        return;
    for (uint32_t i = 0; i < TRACKS; ++i) {
        uint32_t bit = 1u << i;
        if ((wanted | shown) & bit)
            show(&trigs[i], TRIG + i, !(wanted & bit) ? 0 : (linked & bit) ? GREEN : DIM_WHITE);
    }
    shown = wanted;
}

void tool_leds_release(void)
{
    tool_leds_update(0, 0, 0);
}
