/**
 * @file dk/sample/pcm_render.h
 *
 * The PCM renderer adds a mono 16-bit sample to a Q31 output buffer with a gain.
 *
 * Use it in a voice that plays a sample on the ColdFire. You give the sample, the output buffer, the number of frames and the gain.
 */
#ifndef DK_SAMPLE_PCM_RENDER_H
#define DK_SAMPLE_PCM_RENDER_H

#include <stdint.h>

/** The mono PCM renderer, version 1. */
#define DK_PCM_RENDER_ABI 1u

/**
 * A mono PCM renderer: it adds `frames` samples of `pcm`, times a gain, to `output`, and limits the sum to the Q31 range.
 * You own the voice state. `pcm` and `output` must not overlap, and the renderer does not keep them.
 * @param pcm the source samples
 * @param output the Q31 output buffer
 * @param frames the number of samples in both buffers
 * @param gain_q8 the gain, 0 to 256; 256 is unity
 */
typedef void dk_pcm_render_fn(const int16_t *pcm, int32_t *output, uint32_t frames,
                              uint32_t gain_q8);

/**
 * Adds mono 16-bit samples, times a gain, to a Q31 output buffer. A sum out of range stays at the limit.
 * @param pcm the source samples
 * @param output the Q31 output buffer
 * @param frames the number of samples in both buffers
 * @param gain_q8 the gain, 0 to 256; 256 is unity. A larger gain is not checked
 */
static inline void dk_pcm_mix_mono(const int16_t *pcm, int32_t *output, uint32_t frames,
                                   uint32_t gain_q8)
{
    int32_t scale = (int32_t)(gain_q8 << 8);
    for (uint32_t i = 0; i < frames; ++i) {
        int32_t sample = pcm[i] * scale;
        int32_t mixed;
        if (__builtin_add_overflow(output[i], sample, &mixed))
            mixed = sample < 0 ? INT32_MIN : INT32_MAX;
        output[i] = mixed;
    }
}

#endif
