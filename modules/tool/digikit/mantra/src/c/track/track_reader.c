/* track_reader: see track_reader.h. */
#include "track_reader.h"

#include <dk/core/log.h>
#include <dk/platform/trig_edit.h>

#define DEFAULT_LENGTH 16u

static dk_sequencer *sequencer;
static int is_length_logged;
static int is_trigs_logged;

void track_reader_init(dk_sequencer *seq)
{
    sequencer = seq;
    is_length_logged = 0;
    is_trigs_logged = 0;
}

/* DK_E_BUSY (no live pattern) and DK_E_RANGE (pattern change) are temporary. */
static int is_temporary(int32_t r)
{
    return r == DK_E_BUSY || r == DK_E_RANGE;
}

static void log_once(int *is_logged, const char *message, int32_t r)
{
    if (!*is_logged)
        dk_log(DK_LOG_WARN, message, (uint32_t)r);
    *is_logged = 1;
}

uint32_t track_reader_length(uint32_t track)
{
    uint32_t length = 0;
    const int32_t r = dk_sequencer_track_length(sequencer, track, &length);
    if (r == DK_OK)
        return length <= GENERATOR_MAX_STEPS ? length : 0;
    if (r == DK_E_NOT_FOUND)
        return DEFAULT_LENGTH;
    if (!is_temporary(r))
        log_once(&is_length_logged, "mantra length refused", r);
    return 0;
}

int track_reader_trigs(uint32_t track, uint8_t out[GENERATOR_MASK_BYTES])
{
    dk_trig_state state;
    const int32_t r = dk_sequencer_trigs(sequencer, track, &state);
    if (r == DK_OK) {
        for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
            out[b] = (uint8_t)(state.trig[b] & ~state.muted[b]);
        return 1;
    }
    if (!is_temporary(r))
        log_once(&is_trigs_logged, "mantra trigs refused", r);
    return 0;
}

int32_t track_reader_position(uint32_t track)
{
    uint32_t step;
    if (dk_sequencer_position(sequencer, track, &step) != DK_OK)
        return -1;
    return (int32_t)step;
}

int track_reader_is_stopped(uint32_t track)
{
    uint32_t step;
    return dk_sequencer_position(sequencer, track, &step) == DK_E_STATE;
}

int32_t track_reader_pattern_page(void)
{
    return dk_sequencer_page(sequencer);
}
