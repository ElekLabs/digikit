/* track_settings: the stored settings of each track, under the keys "t0" to "t15".
 * There is no cache, as the settings can change at any time. */
#ifndef TRACK_SETTINGS_H
#define TRACK_SETTINGS_H
#include <dk/platform/settings.h>

#include "../generator/generators.h"
#include "track_value.h"

/* A missing or unreadable value gives off, the first generator and defaults. */
typedef struct track_setting {
    uint32_t on;
    /* 0 when this build lacks the stored generator (`gone`). The stored value stays. */
    const dk_generator_info *generator;
    uint32_t gone;
    /* In declared order, each in its range, else the default. */
    int32_t values[GENERATOR_MAX_PARAMS];
} track_setting;

typedef enum track_set_result {
    TRACK_SET_WRITTEN,
    TRACK_SET_SAME, /* the track had exactly that: nothing written */
    TRACK_SET_STALE /* stale revision and a different value: nothing written */
} track_set_result;

/* `tracks` is at most 16. */
void track_settings_init(dk_settings *settings, uint32_t tracks);

void track_settings_read(uint32_t track, track_setting *out);

/* Differs when any track's stored value differs. */
uint32_t track_settings_revision(void);

/* A hash of the stored value of `track`; 0 for a bad track. */
uint32_t track_settings_track_revision(uint32_t track);

/* Sets `track` on or off, with `g` and its first `given` values, also values equal to the
 * default. The same settings give TRACK_SET_SAME with any revision.
 * Returns DK_E_RANGE, DK_E_NOT_FOUND (no generator) or the store's error, with no change. */
int32_t track_settings_set(uint32_t track, uint32_t on, const dk_generator_info *g,
                           const int32_t *values, uint32_t given, uint32_t seen_revision,
                           track_set_result *result);

/* As `track_settings_set`, but stores only param `param`, so that a new default of the others
 * still reaches the track. */
int32_t track_settings_set_param(uint32_t track, uint32_t on, const dk_generator_info *g,
                                 uint32_t param, int32_t value, uint32_t seen_revision,
                                 track_set_result *result);

/* Switches `track` on or off and keeps the rest, also a missing generator.
 * Returns DK_E_NOT_FOUND when nothing readable is stored. */
int32_t track_settings_set_on(uint32_t track, uint32_t on, uint32_t seen_revision,
                              track_set_result *result);

#endif
