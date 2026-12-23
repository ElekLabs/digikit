/* test/sequencer-trig-edit: edits the trigs of one track through the sequencer service when a test asks, for the device test of the trig edit (docs/plans/sequencer-change.md 12.10). The edit has to run in the
 * UI task as this module (the service refuses another source), and the SysEx commands run in the MIDI task, so the command only stores the request and the pass callback (`dk_sequencer_on_pass`, which runs in the
 * UI task as the module whenever a track it owns begins a pass: the transport plays) makes the calls. The module owns every voice track from `init`. Commands (the `sequencer_trig_edit_test` range of sdk/decl/protocol/ranges.toml):
 *
 *   0x0c  request:  body = op (u8), track (u8), then for the op 'e' the 48 bytes of a `dk_trig_edit` (set, clear, mute). Ops: 'e' edits the track, 'r' only reads it.
 *                   Status 0 (stored) or DK_E_BUSY while the earlier request is not served, DK_E_FORMAT for a bad body.
 *   0x0d  result:   no body. Reply: done (u8, 1 when the last request is served), the result of the claim (BE32), the result of the edit (BE32), the result of the read made after it (BE32), then the 32 bytes of the
 *                   `dk_trig_state` that read gave (trigs, then muted): 1 + 12 + 32 bytes, then the ticks the edit call took and the frequency of that counter in Hz (BE32 each; 0 without a counter): 53 bytes.
 */
#include <dk/core/bytes.h>
#include <dk/core/module.h>
#include <dk/shared/imports.h>
#include <dk/platform/host.h>
#include <dk/platform/trig_edit.h>

typedef uint32_t u32;
typedef uint8_t u8;

#define BARRIER() __asm__ volatile("" ::: "memory")

static dk_sequencer *seq;

/* the request: written by the MIDI task, read by the UI task; `asked` counts requests and is written last */
static volatile u32 asked, served;
static u8 op, track;
static dk_trig_edit want;
/* the answer: written by the UI task before `served` */
static int32_t r_claim, r_edit, r_read;
static dk_trig_state seen;
/* the device's free-running profiling counter (`dk_debug_span_clock`) and its frequency: the ticks the edit call took (0 when the device has none) */
static volatile const u32 *clock_at;
static u32 clock_hz, edit_ticks;

static void serve(void *arg, u32 event)
{
    (void)arg;
    (void)event;
    u32 n = asked;
    if (n == served)
        return;
    BARRIER();
    r_claim = r_edit = 0;
    if (op == 'e') {
        u32 before = clock_at ? *clock_at : 0;
        r_edit = dk_sequencer_edit_trigs(seq, track, &want);
        edit_ticks = clock_at ? *clock_at - before : 0;
    }
    r_read = dk_sequencer_trigs(seq, track, &seen);
    BARRIER();
    served = n;
}

static int32_t request(u32 cmd, u32 seqno, const void *body, u32 len, void *reply)
{
    const u8 *in = body;
    u32 i;
    (void)cmd;
    (void)seqno;
    (void)reply;
    if (len < 2u || (in[0] == 'e' ? len != 2u + 48u : len != 2u))
        return DK_E_FORMAT;
    if (asked != served)
        return DK_E_BUSY;
    op = in[0];
    track = in[1];
    for (i = 0; op == 'e' && i < 48u; ++i)
        ((u8 *)&want)[i] = in[2u + i];
    BARRIER();
    asked = asked + 1u;
    return 0;
}

static int32_t result(u32 cmd, u32 seqno, const void *body, u32 len, void *reply)
{
    u8 *out = reply;
    u32 i;
    (void)cmd;
    (void)seqno;
    (void)body;
    (void)len;
    out[0] = asked == served;
    dk_bytes_put32(out + 1, (u32)r_claim);
    dk_bytes_put32(out + 5, (u32)r_edit);
    dk_bytes_put32(out + 9, (u32)r_read);
    for (i = 0; i < 32u; ++i)
        out[13u + i] = ((const u8 *)&seen)[i];
    dk_bytes_put32(out + 45, edit_ticks);
    dk_bytes_put32(out + 49, clock_hz);
    return 53;
}

static int32_t init(dk_module_ctx *ctx)
{
    int32_t r = dk_sequencer_open(ctx, &seq);
    if (r != 0)
        return r;
    r = dk_sequencer_shape_claim(seq, (1u << dk_device_track_count()) - 1u);
    if (r != 0)
        return r;
    r = dk_sequencer_on_pass(seq, serve, 0);
    if (r != 0)
        return r;
    clock_at = (volatile const u32 *)(uintptr_t)dk_debug_span_clock(&clock_hz);
    (void)dk_host_register(0x0c, 1, request);
    (void)dk_host_register(0x0d, 1, result);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
