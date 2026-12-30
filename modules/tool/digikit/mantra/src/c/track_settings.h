/* track_settings: the settings of digikit/mantra, one stored value per track (track_value.h), and the one
 * owner of the settings keys "t0" to "t15". A track is on or off, has a chosen generator and its values.
 *
 * The settings can change under the module at any time (the Workbench page, the device, a project switch),
 * so nothing is cached: every read goes to the store. The `revision` is a hash of what the store holds, so
 * it follows each change without any state of its own.
 *
 * Size: a value is at most TRACK_VALUE_MAX (128) bytes, plus 21 for the key and the record, for 16 tracks:
 * 2384 bytes of the 8 KiB record. With today's two generators a value is at most 40 + 21 bytes. A track with
 * nothing set holds no entry. */
#ifndef TRACK_SETTINGS_H
#define TRACK_SETTINGS_H
#include <dk/platform/settings.h>

#include "generators.h"
#include "track_value.h"

/* What the settings give a track now. A value that is missing or unreadable is off, with the first generator
 * of the table and its defaults. */
typedef struct track_setting {
    uint32_t on;
    /* The chosen generator, or 0 when the stored one is not in this build (gone): the track plays as
     * programmed and the stored value is kept. */
    const dk_generator_info *generator;
    uint32_t gone;
    /* The values of `generator` in the order it declares them, each held to its range; the defaults for
     * those not stored. Unused when `generator` is 0. */
    int32_t values[GENERATOR_MAX_PARAMS];
} track_setting;

typedef enum track_set_result {
    TRACK_SET_WRITTEN, /* the track holds the new value now */
    TRACK_SET_SAME,    /* the track already held exactly that: nothing written */
    TRACK_SET_STALE /* the revision is not the track's current one and the value differs: nothing written */
} track_set_result;

/* Reads the settings of `tracks` tracks (at most 16) through `settings`. */
void track_settings_init(dk_settings *settings, uint32_t tracks);

/* The settings of `track` as the store holds them now. */
void track_settings_read(uint32_t track, track_setting *out);

/* The revision of all the settings: it differs whenever any track's stored value differs. */
uint32_t track_settings_revision(void);

/* The revision of `track`, 0 for a track the device lacks: a hash of what is stored for it. A change of
 * another track leaves it as it is. */
uint32_t track_settings_track_revision(uint32_t track);

/* Sets `track` to `on` with the generator `g` and its first `given` values. Given values are stored whether
 * or not they equal the default; the others stay as stored for `g` on this track, else read as defaults.
 * Each value is held to its range.
 *
 * Safe to repeat: when the track already holds exactly that, the result is TRACK_SET_SAME whatever
 * `seen_revision` is. Otherwise a `seen_revision` that is not the track's current revision gives
 * TRACK_SET_STALE and writes nothing; else the value is written.
 * DK_E_RANGE for a track the device lacks or more values than `g` declares; DK_E_NOT_FOUND for no
 * generator; or the store's own refusal. Nothing is changed on an error. */
int32_t track_settings_set(uint32_t track, uint32_t on, const dk_generator_info *g,
                           const int32_t *values, uint32_t given, uint32_t seen_revision,
                           track_set_result *result);

/* The same as `track_settings_set` with one value given: parameter `param` of `g` is stored as `value`, the
 * others stay as stored (a value never given stays unstored, so a later change of its default reaches the
 * track). DK_E_RANGE for a track the device lacks or a `param` that `g` lacks. */
int32_t track_settings_set_param(uint32_t track, uint32_t on, const dk_generator_info *g,
                                 uint32_t param, int32_t value, uint32_t seen_revision,
                                 track_set_result *result);

/* Turns `track` on or off and changes nothing else: the stored generator (even one this build lacks) and its
 * values stay. The same rules as `track_settings_set` for a repeat and a stale revision. DK_E_RANGE for a
 * track the device lacks; DK_E_NOT_FOUND when nothing readable is stored for it. */
int32_t track_settings_set_on(uint32_t track, uint32_t on, uint32_t seen_revision,
                              track_set_result *result);

#endif
