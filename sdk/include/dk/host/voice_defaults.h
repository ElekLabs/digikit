/**
 * @file dk/host/voice_defaults.h
 *
 * Voice defaults are the values that the parameters of a peer voice start from.
 *
 * Use it when your machine must start from its defaults. Export the global const `<prefix>_defaults`, a `dk_voice_defaults`, with the same numbers as your `dk_machine_page_add_param` calls.
 * `<prefix>` is the `dsp` name of your `[[machine]]`, else its id with `-` changed to `_`.
 *
 * The voice uses a default until the knob of the track changes from its value at the time the machine was chosen.
 * This matters on a device that keeps the knob values of the previous machine. A voice without the export reads the knob values from the start.
 */
#ifndef DK_HOST_VOICE_DEFAULTS_H
#define DK_HOST_VOICE_DEFAULTS_H
/* For maintainers: hand-written. patchkit packs the values into the header of the voice (runtime/platform/peer-audio/src/peer/payload.h, DKPV 3) as value << 8, as the voice host reads a
   parameter. */

#include <stdint.h>

#define DK_VOICE_NO_DEFAULT (-1) /**< the parameter reads its knob value from the start */
#define DK_VOICE_DEFAULT_MAX 255 /**< the highest default */

/** The default values of the parameters of a voice. */
typedef struct dk_voice_defaults {
    int32_t value
        [8]; /**< entry n is the default of parameter n: 0 to `DK_VOICE_DEFAULT_MAX`, or `DK_VOICE_NO_DEFAULT`. Set the entries past your last parameter to `DK_VOICE_NO_DEFAULT` */
} dk_voice_defaults;

#endif
