#ifndef DK_PEER_AUDIO_VOICE_PAYLOAD_H
#define DK_PEER_AUDIO_VOICE_PAYLOAD_H

/* The packed voice (peer/payload.h) as MAIN reads it: the header words and the checks of an install request. */

#include <dk/host/voice_host.h>
#include <stdint.h>

/* Header word `index` of the payload (big endian). */
uint32_t voice_payload_word(const uint8_t *payload, uint32_t index);
/* The checks of a payload that MAIN can make: the header of peer/payload.h, and the host's limits. DK_E_FORMAT for a bad payload, DK_E_NOMEM for one that does not fit. */
int32_t voice_payload_check(const dk_voice_install *req);

#endif
