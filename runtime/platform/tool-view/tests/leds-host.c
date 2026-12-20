/* Fake the three read-only native operands, clock and pulse call. */
#include <assert.h>
#include <string.h>
#include "../src/leds.c"

static uint8_t stock[50], pulse[50];
static uint32_t time_left[50], clock_blocks, calls;
const uintptr_t led_base_lit = (uintptr_t)stock;
const uintptr_t led_color_lit = (uintptr_t)pulse;
const uintptr_t led_ticks_lit = (uintptr_t)time_left;

uint32_t dkrt_blocks(void)
{
    return clock_blocks;
}

void dk_fw_input_led_pulse(uint32_t id, uint32_t ticks, uint32_t color)
{
    assert(id == 8 || (id >= 26 && id <= 41));
    ++calls;
    time_left[id - 1] = ticks;
    pulse[id - 1] = (uint8_t)color;
}

static uint8_t visible(unsigned channel)
{
    return time_left[channel] ? pulse[channel] : stock[channel];
}

static void record(void)
{
    clock_blocks = UINT32_MAX - 40;
    tool_leds_update(1, 0, 0);
    assert(visible(7) == 0x11);
    clock_blocks += 512;
    tool_leds_update(1, 0, 0);
    assert(visible(7) == 1);
    tool_leds_update(2, 0, 0);
    assert(visible(7) == 0x11);
    clock_blocks += 1024;
    time_left[7] = 3;
    tool_leds_update(2, 0, 0);
    assert(visible(7) == 0x11 && time_left[7] > 3);
    tool_leds_update(0, 0, 0);
    assert(visible(7) == 1);
    tool_leds_update(1, 0, 0);
    assert(visible(7) == 0x11);
    tool_leds_release();
    assert(visible(7) == 1);
}

static void tracks(void)
{
    stock[25] = 6;
    tool_leds_update(0, 0x8001, 0x8007);
    assert(visible(25) == 0x21 && visible(26) == 0x7a && visible(27) == 0x7a);
    assert(visible(40) == 0x21 && calls == 4);
    tool_leds_update(0, 0x8001, 0x8007);
    assert(calls == 4);
    tool_leds_update(0, 2, 3);
    assert(visible(25) == 0x7a && visible(26) == 0x21);
    assert(visible(27) == 1 && visible(40) == 1);
    stock[25] = 2;
    tool_leds_release();
    assert(visible(25) == 2 && visible(26) == 1);
    assert(stock[25] == 2 && calls == 10);
    tool_leds_release();
    assert(calls == 10);
}

static void sequencer(void)
{
    stock[9] = 0x11;
    tool_leds_update(2, 0xffff, 0xffff);
    assert(calls == 1 && visible(7) == 0x11);
    stock[9] = 1;
    time_left[9] = 4;
    tool_leds_update(2, 0xffff, 0xffff);
    assert(calls == 1);
    time_left[9] = 0;
    stock[25] = 0x11;
    tool_leds_update(2, 0, 3);
    assert(visible(25) == 0x11 && visible(26) == 0x7a);
    stock[25] = 1;
    stock[26] = 0x11;
    tool_leds_update(2, 0, 3);
    assert(visible(25) == 0x7a && visible(26) == 0x11);
    stock[9] = 0x11;
    tool_leds_update(2, 0, 3);
    assert(visible(25) == 1 && visible(26) == 0x11 && visible(7) == 0x11);
    tool_leds_release();
    assert(visible(9) == 0x11 && visible(26) == 0x11);
}

static void preemption(void)
{
    stock[7] = 0x71;
    time_left[25] = 7;
    pulse[25] = 0x11;
    tool_leds_update(2, 1, 1);
    assert(!calls && visible(7) == 0x71 && visible(25) == 0x11);
    stock[7] = 1;
    time_left[25] = 0;
    tool_leds_update(2, 1, 1);
    assert(calls == 2 && visible(7) == 0x11 && visible(25) == 0x21);
    pulse[25] = 0x41;
    time_left[7] = 160;
    tool_leds_release();
    assert(calls == 2 && visible(25) == 0x41 && time_left[7] == 160);
}

int main(int argc, char **argv)
{
    assert(argc == 2);
    memset(stock, 1, sizeof stock);
    if (!strcmp(argv[1], "record"))
        record();
    else if (!strcmp(argv[1], "tracks"))
        tracks();
    else if (!strcmp(argv[1], "sequencer"))
        sequencer();
    else if (!strcmp(argv[1], "preemption"))
        preemption();
    else
        return 1;
    return 0;
}
