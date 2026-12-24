/**
 * @file dk/host/voice_defaults.h
 *
 * Voice defaults are the default values that the build packs into the voice of a peer machine.
 *
 * The host does not read them. The parameters that `dk_machine_page_add_param` declares hold the defaults, and the firmware applies them when the user chooses the machine.
 * You can export the global const `<prefix>_defaults`, a `dk_voice_defaults`, and the build checks it.
 * `<prefix>` is the `dsp` name of your `[[machine]]`, else its id with `-` changed to `_`.
 */
#ifndef DK_HOST_VOICE_DEFAULTS_H
#define DK_HOST_VOICE_DEFAULTS_H
/* For maintainers: patchkit packs the values into the header of the voice (runtime/platform/peer-audio/src/peer/payload.h, DKPV 3) as value << 8, as the voice host reads a
   parameter. */

#include <stdint.h>

#define DK_VOICE_NO_DEFAULT (-1) /**< no default for this parameter */
#define DK_VOICE_DEFAULT_MAX 255 /**< the highest default */

/** The default values of the parameters of a voice. */
typedef struct dk_voice_defaults {
    int32_t value
        [8]; /**< entry n is the default of parameter n: 0 to `DK_VOICE_DEFAULT_MAX`, or `DK_VOICE_NO_DEFAULT`. Set the entries past your last parameter to `DK_VOICE_NO_DEFAULT` */
} dk_voice_defaults;

#endif
