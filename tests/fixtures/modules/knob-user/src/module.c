/* test/knob-user: reads and sets a knob of the device by the parameter calls, for the device test of the device-knobs service. The calls are for the UI task and a SysEx command
   runs in the MIDI task, so the command stores the request and the module's tick serves it.

     0x0e  request: op (u8), track (u8), item (BE32), value (BE32), 10 bytes. 'f' the first knob of the track; 'r' the knob `item` of the track: its value and label;
                    's' sets it; 'i' the flags of its `dk_param_info`, in `value`, and its label; 'l' gives the whole item number of the knob whose name (the low 16 bits) is `item`;
                    'n' walks the list of the modules' parameters from the start and counts the knobs of the device in it; 'm' the mark of the track's sound, in `value`;
                    'c' the marked tracks of the live kit, in `value`;
                    't' takes the marks of the tracks in `value`;
                    'q' nothing: only the answer.
           reply:   done (u8), result (BE32), item (BE32), value (BE32), live kit (BE32), label (32 bytes): 49 bytes. */
#include <dk/core/bytes.h>
#include <dk/core/module.h>
#include <dk/device_knobs/gen/imports.h>
#include <dk/platform/host.h>
#include <dk/platform/parameters.h>
#include <dk/shared/imports.h>

#define BARRIER() __asm__ volatile("" ::: "memory")

static volatile uint32_t asked, served;
static uint8_t op, track;
static uint32_t item, value;
static int32_t result, got;
static uint32_t kit, found;
static dk_param_info_t info;

static void serve(void)
{
    dk_param_id id;
    if (op == 'm') {
        uint32_t mark = 0;
        result = dk_device_knobs_sound_mark(track, &mark);
        got = (int32_t)mark;
        return;
    }
    if (op == 'c') {
        uint32_t tracks = 0;
        result = dk_device_knobs_replaced(dk_device_knobs_live_kit(), &tracks);
        got = (int32_t)tracks;
        return;
    }
    if (op == 't') {
        result = dk_device_knobs_replaced_take(dk_device_knobs_live_kit(), (uint32_t)value);
        return;
    }
    result = dk_device_knobs_first(track, &id);
    if (result != DK_OK || op == 'f') {
        found = result == DK_OK ? id.item : 0;
        return;
    }
    /* the module part of a device knob is that of the first knob */
    if (op == 'l') {
        /* a saved name holds a tag of the knob's row: found by going over the knobs */
        while ((id.item & 0xffffu) != item && (result = dk_param_next(&id)) == DK_OK)
            ;
        found = result == DK_OK ? id.item : 0;
        return;
    }
    id.item = item;
    found = item;
    if (op == 's') {
        result = dk_param_set(id, track, (int32_t)value);
    } else if (op == 'i') {
        result = dk_param_info(id, &info);
        got = info.flags;
    } else if (op == 'r') {
        result = dk_param_get(id, track, &got);
        if (result == DK_OK)
            result = dk_param_info(id, &info);
    } else {
        /* the modules' list never holds a knob of the device */
        dk_param_id at = {0, 0};
        const uint32_t device = id.module;
        got = 0;
        while (dk_param_next(&at) == DK_OK)
            got += at.module == device;
        result = DK_OK;
    }
}

static void tick(dk_module_ctx *ctx)
{
    (void)ctx;
    const uint32_t n = asked;
    if (n == served)
        return;
    BARRIER();
    /* the kit of the pass that reads the value: a later pass may see another one */
    kit = dk_device_knobs_live_kit();
    serve();
    /* a busy service is asked again in the next pass */
    if (result == DK_E_BUSY)
        return;
    BARRIER();
    served = n;
}

static int32_t command(uint32_t cmd, uint32_t seqno, const void *body, uint32_t len, void *reply)
{
    const uint8_t *in = body;
    uint8_t *out = reply;
    (void)cmd;
    (void)seqno;
    if (len < 1u)
        return DK_E_FORMAT;
    if (in[0] == 'q') {
        out[0] = asked == served;
        dk_bytes_put32(out + 1, (uint32_t)result);
        dk_bytes_put32(out + 5, found);
        dk_bytes_put32(out + 9, (uint32_t)got);
        dk_bytes_put32(out + 13, kit);
        for (uint32_t i = 0; i < sizeof info.label; i++)
            out[17 + i] = (uint8_t)info.label[i];
        return 17 + (int32_t)sizeof info.label;
    }
    if (asked != served || len != 10u)
        return DK_E_BUSY;
    op = in[0];
    track = in[1];
    item = dk_bytes_get32(in + 2);
    value = dk_bytes_get32(in + 6);
    BARRIER();
    asked = asked + 1u;
    return 0;
}

static int32_t init(dk_module_ctx *ctx)
{
    (void)ctx;
    return dk_host_register(0x0e, 1, command);
}

const dk_module_def dk_module = {.init = init, .tick = tick};
