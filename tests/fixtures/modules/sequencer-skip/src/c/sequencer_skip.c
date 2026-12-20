/* test/sequencer-skip: skips track 1 (index 0) in `init`. Opening the service makes the hard NEED on the `sequencer` service, so the card's service file is loaded with it. There is no
 * `fini`: the service lifts the claim when this module unloads (`Provider::detach`), which is what the fixture shows. A refusal of either call (not 0) fails the init and the module does
 * not load.
 *
 * Once the UI runs, `tick` asks the service for the length of track 1 (`dk_sequencer_track_length`) and keeps each new answer (not "no pattern yet", DK_E_BUSY) in the runtime's
 * log ring as one event the device test reads from guest memory (no log protocol is needed): the message "length" with the steps, or "refused" with the error code. It asks before the
 * transport has ever played, which is what the length test shows. */
#include <dk/core/log.h>
#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/shared/imports.h>
#include <dk/shared/log_kinds.h>

static dk_sequencer *seq;
static int32_t last_result = DK_E_BUSY;
static uint32_t last_length;

static void keep(uint32_t w0, uint32_t w1, uint32_t value)
{
    /* the words of a dk_log message: its text four words (big-endian bytes, NUL-padded), then the value */
    const uint32_t a[5] = {w0, w1, 0u, 0u, value};
    dk_log_event(DK_LOG_MOD_LOG, DK_LOG_F_KEEP, a);
}

static int32_t init(dk_module_ctx *ctx)
{
    int32_t r = dk_sequencer_open(ctx, &seq);
    if (r != 0)
        return r;
    return dk_sequencer_skip_tracks(seq, 1u << 0);
}

static void tick(dk_module_ctx *ctx)
{
    (void)ctx;
    uint32_t length = 0;
    int32_t r = dk_sequencer_track_length(seq, 0u, &length);
    if (r == DK_E_BUSY)
        return;
    if (r == last_result && (r != 0 || length == last_length))
        return;
    last_result = r;
    last_length = length;
    if (r == 0)
        keep(0x6c656e67u /* "leng" */, 0x74680000u /* "th" */, length);
    else
        keep(0x72656675u /* "refu" */, 0x73656400u /* "sed" */, (uint32_t)r);
}

const dk_module_def dk_module = {.init = init, .tick = tick};
