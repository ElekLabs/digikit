/**
 * @file dk/core/track_name.h
 *
 * The name of a track as the user reads it on a device. Use this function for each text about a track.
 */
#ifndef DK_CORE_TRACK_NAME_H
#define DK_CORE_TRACK_NAME_H
/* For maintainers: hand-written; the words are generated from devices/<device>.toml [[track]]. The FX track comes after the tracks with a
 * sound (dkdevice-model), so its number is their count. */
#include <dk/core/text.h>
#include <dk/runtime/gen/imports.h>
#include <dk/shared/tracks.h>
#include <stdint.h>

/** The buffer size of the longest track name and its NUL. */
enum { DK_TRACK_NAME_BYTES = 16 };

/**
 * Writes the name of a track, for example "TRACK 3" or "FX".
 *
 * @param out the buffer
 * @param cap the size of `out`, `DK_TRACK_NAME_BYTES` or more for the full name
 * @param track the track number; the first track is 0, and `dk_device_track_count()` is the FX track
 */
static inline void dk_track_name(char *out, uint32_t cap, uint32_t track)
{
    if (track == dk_device_track_count()) {
        dk_text_copy(out, cap, DK_TRACK_FX_NAME);
        return;
    }
    char number[11];
    dk_text_utoa(number, track + 1u);
    dk_text_cat(out, cap, DK_TRACK_NAME_WORD, number);
}

#endif
