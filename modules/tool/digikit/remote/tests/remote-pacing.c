#include <assert.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>

#include "../src/c/remote.c"

_Static_assert(sizeof(u32) == sizeof(uint32_t) && UINT_MAX == UINT32_MAX,
               "remote pacing requires 32-bit unsigned int");

static dk_host_cmd_fn *handlers[256];
static uint32_t blocks;
static unsigned calls, last_encoder;
static int last_delta, callback_result;
static unsigned events;
static uint32_t ev_kind, ev_flags, ev_a[5];

void dk_log_event(uint32_t kind, uint32_t flags, const uint32_t *a)
{
    events++;
    ev_kind = kind;
    ev_flags = flags;
    for (int i = 0; i < 5; i++)
        ev_a[i] = a[i];
}

uint32_t dk_time_blocks(void)
{
    return blocks;
}
static int input_token;
int32_t dk_input_open(dk_module_ctx *ctx, dk_input **out)
{
    (void)ctx;
    *out = (dk_input *)&input_token;
    return 0;
}
static int key_calls;
static unsigned last_key, last_down;
int32_t dk_input_key(dk_input *in, uint32_t code, uint32_t down)
{
    (void)in;
    key_calls++;
    last_key = code;
    last_down = down;
    return code == 127u ? -1 : 0; /* core/input refuses a code outside the device's keys */
}
/* The settings page of the module is tested on the host UI model (runtime/platform/ui/host); here its calls do nothing. */
void dk_ui_menu_add_text(dk_ui_menu *m, const char *text)
{
    (void)m;
    (void)text;
}
void dk_ui_menu_add_action(dk_ui_menu *m, const char *text, dk_ui_action_fn *run, void *arg,
                           int32_t value)
{
    (void)m;
    (void)text;
    (void)run;
    (void)arg;
    (void)value;
}
void dk_ui_menu_refresh(dk_ui_menu *m)
{
    (void)m;
}
int32_t dk_input_turn(dk_input *in, uint32_t encoder, int32_t delta)
{
    (void)in;
    calls++;
    last_encoder = encoder;
    last_delta = delta;
    return callback_result;
}

int32_t dk_host_register(uint32_t first, uint32_t count, dk_host_cmd_fn *handler)
{
    assert(count >= 1 && first + count <= 256);
    for (u32 c = first; c < first + count; c++) {
        assert(!handlers[c]);
        handlers[c] = handler;
    }
    return 0;
}
void dk_log(uint32_t level, const char *message, uint32_t value)
{
    (void)level;
    (void)message;
    assert(value == 0);
}

static void accepted(u32 encoder, int delta, int expected)
{
    u8 body[] = {(u8)encoder, (u8)(s8)delta}, out[1];
    unsigned before = calls, logged = events;
    assert(handlers[0x39](0x39, 1, body, 2, out) == 1);
    int taken = (s8)out[0];
    if (taken != expected)
        fprintf(stderr, "encoder %u delta %d at %u: expected %d, got %d\n", encoder, delta, blocks,
                expected, taken);
    assert(taken >= -30 && taken <= 30);
    assert(taken == expected);
    assert(calls == before + (expected != 0));
    /* INPUT_TAKEN (41) at debug level only when the decoder took a delta: a turn (2), the encoder, the delta. */
    assert(events == logged + (expected != 0));
    if (expected) {
        assert(last_encoder == encoder);
        assert(last_delta == expected);
        assert(ev_kind == 41u && ev_flags == (3u << 1) && ev_a[0] == 2u && ev_a[1] == encoder &&
               (int)ev_a[2] == expected);
    }
}

/* The commands of the module as the host sends them: STATE, KEY, RELEASE, malformed bodies, core/input's refusal.
 * These values were asserted on the device before the move (remote-input.device.test.ts). */
static int32_t send(u32 cmd, const u8 *body, u32 len)
{
    u8 out[4];
    return handlers[cmd](cmd, 1, body, len, out);
}

static void commands(void)
{
    u8 out[4] = {0};
    assert(handlers[0x3e](0x3e, 1, 0, 0, out) == 3);
    assert(out[0] == 1 && out[1] == 1 && out[2] == 30);

    u8 down[] = {2, 1}, up[] = {2, 0};
    assert(send(0x38, down, 2) == 0 && last_key == 2 && last_down == 1);
    assert(send(0x38, up, 2) == 0 && last_key == 2 && last_down == 0);
    assert(send(0x3a, 0, 0) == 0);

    /* a key still held is let go by RELEASE, once */
    int before = key_calls;
    assert(send(0x38, down, 2) == 0);
    assert(send(0x3a, 0, 0) == 0 && key_calls == before + 2 && last_key == 2 && last_down == 0);

    u8 one[] = {1}, bad_down[] = {2, 2}, no_enc[] = {0, 1}, key127[] = {127, 1};
    assert(send(0x38, one, 1) == -50);
    assert(send(0x38, bad_down, 2) == -50);
    assert(send(0x39, no_enc, 2) == -50);
    assert(send(0x38, key127, 2) == -1); /* core/input's result reaches the host */
}

int main(int argc, char **argv)
{
    static int ctx_token;
    assert(dk_module.init((dk_module_ctx *)&ctx_token) == 0);
    (void)argv;
    if (argc > 1) {
        commands();
        return 0;
    }

    accepted(1, 100, 30);
    accepted(1, 100, 0);
    blocks = 95;
    accepted(1, 100, 0);
    blocks = 96;
    accepted(1, 100, 30);
    accepted(2, -100, -30);
    accepted(2, -100, 0);
    blocks = 191;
    accepted(2, -100, 0);
    blocks = 192;
    accepted(2, -100, -30);

    accepted(3, 100, 30);
    accepted(3, -100, -30);
    accepted(3, -100, -30);
    accepted(3, 100, 30);

    accepted(4, 100, 30);
    accepted(5, 100, 30);
    accepted(4, 100, 0);

    callback_result = -7;
    u8 body[] = {6, 100}, out[1];
    unsigned before = calls;
    unsigned logged = events;
    assert(handlers[0x39](0x39, 1, body, 2, out) == -7);
    assert(calls == before + 1 && last_encoder == 6 && last_delta == 30);
    assert(events == logged); /* a refused input is not logged as taken */
    {
        u8 key_down[] = {25, 1};
        assert(handlers[0x38](0x38, 1, key_down, 2, out) == 0);
        assert(events == logged + 1 && ev_a[0] == 1u && ev_a[1] == 25u && ev_a[2] == 1u);
    }
    callback_result = 0;
    accepted(6, 100, 30); /* A refused callback did not consume pending room. */

    /* This multiple of 96 places the next refill across uint32_t wrap. */
    blocks = UINT32_MAX - 63u;
    accepted(7, 100, 30);
    blocks = 31;
    accepted(7, 100, 0); /* 95 blocks after the accepted turn. */
    blocks = 32;
    accepted(7, 100, 30);
    return 0;
}
