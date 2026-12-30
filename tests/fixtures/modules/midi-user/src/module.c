/* test/midi-user: makes the calls of the midi service (<dk/platform/midi.h>) when a test asks, for the service's device test. The calls are for the UI task and a SysEx command
   runs in the MIDI task, so the command only stores the request and the module's tick makes the call.

     0x0e  request: body = op (u8) and its argument. 'a' starts LEARN, 'n' starts it for an action (a `dk_param_id`, 8 bytes, big-endian) and 'z' stops it. 'g' only reads: the `dk_midi_learn` of the last UI pass (28 bytes), the result of
                    `dk_midi_names` for its mapping (BE32) and the names (three pointers). 's' a `dk_midi_mapping` (16 bytes, big-endian), added; for a module knob the fixture
                    finds the knob `level` of test/sine itself. 'd' nothing: deletes the row last listed. 'l' a slot (u8), to read the first used row from it on. 'q' nothing: only read the
                    answer.
           reply:   done (u8, 1 when the last request is served), its result (BE32), the revision (BE32), the row last listed (20 bytes): 29 bytes. */
#include <dk/core/bytes.h>
#include <dk/core/module.h>
#include <dk/shared/imports.h>
#include <dk/midi/gen/imports.h>
#include <dk/platform/host.h>
#include <dk/platform/midi.h>
#include <dk/platform/parameters.h>

#define BARRIER() __asm__ volatile("" ::: "memory")

/* the request: written by the MIDI task, read by the UI task; `asked` counts requests and is written last */
static volatile uint32_t asked, served;
static uint8_t op, slot;
static dk_midi_mapping wanted;
static dk_param_id action;
/* the answer: written by the UI task before `served` */
static int32_t result;
static uint32_t revision;
static dk_midi_row listed;
/* LEARN as of the last UI pass, for 'g' */
static dk_midi_learn learn;
static dk_midi_knob_names names;
static int32_t named;

static void tick(dk_module_ctx *ctx)
{
    (void)ctx;
    revision = dk_midi_revision();
    if (dk_midi_learn_show(&learn) == DK_OK)
        named = dk_midi_names(&learn.mapping, &names);
    uint32_t n = asked;
    if (n == served)
        return;
    BARRIER();
    if (op == 's') {
        result = dk_midi_target_kind(&wanted) == DK_MIDI_MODULE
                     ? dk_param_find("test/sine", "level", &wanted.param)
                     : DK_OK;
        if (result == DK_OK)
            result = dk_midi_add(&wanted);
    } else if (op == 'a') {
        result = dk_midi_learn_start();
    } else if (op == 'n') {
        result = dk_midi_learn_action(&action);
    } else if (op == 'z') {
        result = dk_midi_learn_stop();
    } else if (op == 'd') {
        result = dk_midi_delete(&listed);
    } else {
        result = dk_midi_list(slot, &listed, 1);
    }
    /* a busy service is asked again in the next pass */
    if (result == DK_E_BUSY)
        return;
    revision = dk_midi_revision();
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
        dk_bytes_put32(out + 5, revision);
        for (uint32_t i = 0; i < sizeof listed; i++)
            out[9 + i] = ((const uint8_t *)&listed)[i];
        return 9 + (int32_t)sizeof listed;
    }
    if (in[0] == 'g') {
        for (uint32_t i = 0; i < sizeof learn; i++)
            out[i] = ((const uint8_t *)&learn)[i];
        dk_bytes_put32(out + sizeof learn, (uint32_t)named);
        for (uint32_t i = 0; i < sizeof names; i++)
            out[sizeof learn + 4 + i] = ((const uint8_t *)&names)[i];
        return (int32_t)(sizeof learn + 4 + sizeof names);
    }
    if (asked != served)
        return DK_E_BUSY;
    const uint32_t bare = in[0] == 'a' || in[0] == 'z' || in[0] == 'd';
    const uint32_t args = in[0] == 's'   ? sizeof wanted
                          : in[0] == 'n' ? sizeof action
                          : bare         ? 0u
                                         : 1u;
    if (len != 1u + args)
        return DK_E_FORMAT;
    op = in[0];
    if (op == 's') {
        for (uint32_t i = 0; i < sizeof wanted; i++)
            ((uint8_t *)&wanted)[i] = in[1 + i];
    } else if (op == 'n') {
        for (uint32_t i = 0; i < sizeof action; i++)
            ((uint8_t *)&action)[i] = in[1 + i];
    } else if (len == 2u) {
        slot = in[1];
    }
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
